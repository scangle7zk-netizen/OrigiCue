import * as React from "react";
import { useNavigate, useParams } from "react-router-dom";
import {
  ArrowLeft,
  Braces,
  Film,
  GitCompare,
  Image as ImageIcon,
  Loader2,
  Save,
  SlidersHorizontal,
  Tag,
  Trash2,
} from "lucide-react";
import {
  VariablePlayground,
  type PromptFieldKey,
} from "@/components/prompts/VariablePlayground";
import { VersionDiffViewer } from "@/components/prompts/VersionDiffViewer";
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
import { Label } from "@/components/ui/label";
import { Skeleton } from "@/components/ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc, toAssetSrc } from "@/lib/ipc";
import { formatDateTime } from "@/lib/utils";
import {
  PROMPT_MODALITY_LABELS,
  PROMPT_SOURCE_LABELS,
  STRUCTURED_TAG_LABELS,
  TARGET_PRESET_LABELS,
  type PromptDetail,
  type PromptVersion,
} from "@/types";

export function PromptDetailPage() {
  const { id } = useParams<{ id: string }>();
  const navigate = useNavigate();
  const { toast } = useToast();

  const [prompt, setPrompt] = React.useState<PromptDetail | null>(null);
  const [loading, setLoading] = React.useState(true);
  const [activeTab, setActiveTab] = React.useState("editor");

  // Draft editor fields for creating the next version
  const [promptEn, setPromptEn] = React.useState("");
  const [promptZh, setPromptZh] = React.useState("");
  const [negativePrompt, setNegativePrompt] = React.useState("");
  const [systemPrompt, setSystemPrompt] = React.useState("");
  const [changelog, setChangelog] = React.useState("");
  const [savingVersion, setSavingVersion] = React.useState(false);
  const [rollingBack, setRollingBack] = React.useState(false);
  const [deleteConfirmOpen, setDeleteConfirmOpen] = React.useState(false);
  const [deletingPrompt, setDeletingPrompt] = React.useState(false);

  const hydrateDraftFromVersion = React.useCallback((ver: PromptVersion | null) => {
    setPromptEn(ver?.promptEn ?? "");
    setPromptZh(ver?.promptZh ?? "");
    setNegativePrompt(ver?.negativePrompt ?? "");
    setSystemPrompt(ver?.systemPrompt ?? "");
    setChangelog("");
  }, []);

  const loadPrompt = React.useCallback(async () => {
    if (!id) return;
    setLoading(true);
    try {
      const detail = await ipc.getPrompt(id);
      setPrompt(detail);
      hydrateDraftFromVersion(detail.latestVersion ?? detail.versions[0] ?? null);
    } catch (err) {
      toast({
        title: "加载提示词详情失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setLoading(false);
    }
  }, [id, hydrateDraftFromVersion, toast]);

  React.useEffect(() => {
    void loadPrompt();
  }, [loadPrompt]);

  const handleSaveNewVersion = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!prompt) return;
    setSavingVersion(true);
    try {
      const latest = prompt.latestVersion ?? prompt.versions[0] ?? null;
      const updated = await ipc.createPromptVersion(prompt.id, {
        promptEn,
        promptZh,
        negativePrompt,
        systemPrompt,
        structuredTags: latest?.structuredTags,
        targetPresets: latest?.targetPresets,
        mediaPath: latest?.mediaPath,
        thumbnailPath: latest?.thumbnailPath,
        providerId: latest?.providerId,
        modelUsed: latest?.modelUsed,
        changelog:
          changelog.trim() || `更新内容生成 v${prompt.versionCount + 1}`,
      });
      setPrompt(updated);
      hydrateDraftFromVersion(updated.latestVersion ?? updated.versions[0] ?? null);
      toast({
        title: `已保存新版本 v${updated.versionCount}`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "保存新版本失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSavingVersion(false);
    }
  };

  const handleRollback = async (
    targetVersionNumber: number,
    note?: string
  ) => {
    if (!prompt) return;
    setRollingBack(true);
    try {
      const updated = await ipc.rollbackPromptVersion(prompt.id, {
        targetVersionNumber,
        changelog: note,
      });
      setPrompt(updated);
      hydrateDraftFromVersion(updated.latestVersion ?? updated.versions[0] ?? null);
      toast({
        title: `已安全回滚至 v${targetVersionNumber}`,
        description: `已生成新版本号 v${updated.versionCount}，所有历史版本完整保留。`,
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "回滚版本失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setRollingBack(false);
    }
  };

  const handleInsertVariable = (
    field: PromptFieldKey,
    variableName: string
  ) => {
    const token = `{{${variableName}}}`;
    if (field === "promptEn") {
      setPromptEn((prev) => (prev ? `${prev} ${token}` : token));
    } else if (field === "promptZh") {
      setPromptZh((prev) => (prev ? `${prev}${token}` : token));
    } else if (field === "systemPrompt") {
      setSystemPrompt((prev) => (prev ? `${prev}\n${token}` : token));
    } else {
      setNegativePrompt((prev) => (prev ? `${prev}, ${token}` : token));
    }
  };

  const handleDeletePrompt = async () => {
    if (!prompt) return;
    setDeletingPrompt(true);
    try {
      await ipc.deletePrompt(prompt.id);
      toast({ title: `已删除提示词「${prompt.title}」`, variant: "success" });
      setDeleteConfirmOpen(false);
      navigate(`/projects/${prompt.projectId}`);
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

  if (loading) {
    return (
      <div className="space-y-4">
        <Skeleton className="h-8 w-56" />
        <Skeleton className="h-44 w-full rounded-xl" />
        <Skeleton className="h-80 w-full rounded-xl" />
      </div>
    );
  }

  if (!prompt) {
    return (
      <Card className="p-8 text-center">
        <p className="text-sm font-medium">未找到该提示词</p>
        <Button
          type="button"
          variant="outline"
          size="sm"
          onClick={() => navigate("/projects")}
          className="mt-4"
        >
          返回项目库
        </Button>
      </Card>
    );
  }

  const latestVersion = prompt.latestVersion ?? prompt.versions[0] ?? null;
  const mediaSrc = toAssetSrc(latestVersion?.mediaAbsolutePath);
  const thumbSrc = toAssetSrc(latestVersion?.thumbnailAbsolutePath);

  const structuredEntries = latestVersion?.structuredTags
    ? (Object.entries(latestVersion.structuredTags).filter(
        ([, val]) => typeof val === "string" && val.trim().length > 0
      ) as Array<[string, string]>)
    : [];

  const presetEntries = latestVersion?.targetPresets
    ? (Object.entries(latestVersion.targetPresets).filter(
        ([, val]) => typeof val === "string" && val.trim().length > 0
      ) as Array<[string, string]>)
    : [];

  return (
    <div className="space-y-6" data-testid="prompt-detail-page">
      {/* Top Bar */}
      <div className="flex flex-wrap items-center justify-between gap-3">
        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => navigate(`/projects/${prompt.projectId}`)}
          className="gap-1.5 px-2 text-xs text-muted-foreground hover:text-foreground"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          返回项目「{prompt.project.name}」
        </Button>

        <Button
          type="button"
          variant="ghost"
          size="sm"
          onClick={() => setDeleteConfirmOpen(true)}
          data-testid="delete-prompt-btn"
          className="gap-1.5 text-xs text-muted-foreground hover:text-destructive"
        >
          <Trash2 className="h-3.5 w-3.5" />
          删除提示词
        </Button>
      </div>

      {/* Prompt Header */}
      <Card>
        <CardHeader className="pb-4">
          <div className="flex flex-wrap items-center gap-1.5">
            <Badge variant="secondary" className="text-[11px]">
              {PROMPT_MODALITY_LABELS[prompt.modality]}
            </Badge>
            <Badge variant="default" className="font-mono text-[11px]">
              最新 v{latestVersion?.versionNumber ?? prompt.versionCount}
            </Badge>
            <Badge variant="outline" className="text-[11px]">
              {PROMPT_SOURCE_LABELS[prompt.sourceType]}
            </Badge>
            {prompt.targetModel && (
              <Badge variant="accent" className="font-mono text-[11px]">
                {prompt.targetModel}
              </Badge>
            )}
          </div>
          <CardTitle className="mt-2 text-xl">{prompt.title}</CardTitle>
          <CardDescription className="text-xs">
            共 {prompt.versions.length} 个版本 · 最后更新于{" "}
            {formatDateTime(prompt.updatedAt)}
          </CardDescription>
          {prompt.tags.length > 0 && (
            <div className="flex flex-wrap gap-1.5 pt-1.5">
              {prompt.tags.map((tag) => (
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

      {/* Main Workspace Tabs */}
      <Tabs value={activeTab} onValueChange={setActiveTab}>
        <TabsList>
          <TabsTrigger value="editor" data-testid="tab-prompt-editor">
            <Braces className="h-3.5 w-3.5" />
            编辑与变量工坊
          </TabsTrigger>
          <TabsTrigger value="versions" data-testid="tab-prompt-versions">
            <GitCompare className="h-3.5 w-3.5" />
            版本历史与 Diff（{prompt.versions.length}）
          </TabsTrigger>
          <TabsTrigger value="assets" data-testid="tab-prompt-assets">
            <Tag className="h-3.5 w-3.5" />
            视觉标签与素材
          </TabsTrigger>
        </TabsList>

        {/* Tab 1: Editor + Live Variable Playground */}
        <TabsContent value="editor" className="pt-2">
          <div className="grid grid-cols-1 items-start gap-6 xl:grid-cols-12">
            {/* Left: Version Editor */}
            <Card className="xl:col-span-7">
              <CardHeader className="pb-3">
                <CardTitle className="flex items-center gap-2 text-sm">
                  <SlidersHorizontal className="h-4 w-4 text-muted-foreground" />
                  提示词版本编辑器
                </CardTitle>
                <CardDescription className="text-xs">
                  修改任意字段后保存，将自动递增生成{" "}
                  <span className="font-mono font-medium">
                    v{(latestVersion?.versionNumber ?? 0) + 1}
                  </span>{" "}
                  并保留完整历史。
                </CardDescription>
              </CardHeader>
              <CardContent>
                <form
                  onSubmit={(e) => void handleSaveNewVersion(e)}
                  className="space-y-4"
                >
                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label htmlFor="editor-prompt-en">英文提示词（Prompt EN）</Label>
                      <CopyButton text={promptEn} label="复制英文" />
                    </div>
                    <Textarea
                      id="editor-prompt-en"
                      data-testid="editor-prompt-en"
                      value={promptEn}
                      onChange={(e) => setPromptEn(e.target.value)}
                      rows={5}
                      placeholder="输入英文提示词，支持 {{subject}} 等动态变量..."
                      className="font-mono text-xs leading-relaxed"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label htmlFor="editor-prompt-zh">中文提示词（Prompt ZH）</Label>
                      <CopyButton text={promptZh} label="复制中文" />
                    </div>
                    <Textarea
                      id="editor-prompt-zh"
                      data-testid="editor-prompt-zh"
                      value={promptZh}
                      onChange={(e) => setPromptZh(e.target.value)}
                      rows={4}
                      placeholder="输入中文提示词，支持 {{主体}} 等动态变量..."
                      className="text-xs leading-relaxed"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label htmlFor="editor-negative-prompt">
                        负面提示词（Negative Prompt）
                      </Label>
                      <CopyButton text={negativePrompt} label="复制负面词" />
                    </div>
                    <Textarea
                      id="editor-negative-prompt"
                      value={negativePrompt}
                      onChange={(e) => setNegativePrompt(e.target.value)}
                      rows={2}
                      placeholder="排除水印、畸变、低清等不需要的元素..."
                      className="font-mono text-xs"
                    />
                  </div>

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label htmlFor="editor-system-prompt">
                        系统提示词（System Prompt，可选）
                      </Label>
                      <CopyButton text={systemPrompt} label="复制系统词" />
                    </div>
                    <Textarea
                      id="editor-system-prompt"
                      value={systemPrompt}
                      onChange={(e) => setSystemPrompt(e.target.value)}
                      rows={2}
                      placeholder="适用于 Agent / 系统指令模板..."
                      className="font-mono text-xs"
                    />
                  </div>

                  <div className="flex flex-col gap-3 rounded-lg border border-border/80 bg-secondary/25 p-3 sm:flex-row sm:items-end">
                    <div className="flex-1 space-y-1.5">
                      <Label htmlFor="editor-changelog">
                        新版本变更说明（Changelog）
                      </Label>
                      <Input
                        id="editor-changelog"
                        data-testid="editor-changelog-input"
                        value={changelog}
                        onChange={(e) => setChangelog(e.target.value)}
                        placeholder={`例如：新增 {{光线}} 变量并优化构图描述`}
                        className="h-9 text-xs"
                      />
                    </div>
                    <Button
                      type="submit"
                      size="sm"
                      disabled={savingVersion}
                      data-testid="save-new-version-btn"
                      className="h-9 shrink-0 gap-1.5 px-4 text-xs"
                    >
                      {savingVersion ? (
                        <>
                          <Loader2 className="h-3.5 w-3.5 animate-spin" />
                          保存中...
                        </>
                      ) : (
                        <>
                          <Save className="h-3.5 w-3.5" />
                          保存为 v{(latestVersion?.versionNumber ?? 0) + 1}
                        </>
                      )}
                    </Button>
                  </div>
                </form>
              </CardContent>
            </Card>

            {/* Right: Variable Playground */}
            <div className="xl:col-span-5">
              <VariablePlayground
                promptEn={promptEn}
                promptZh={promptZh}
                negativePrompt={negativePrompt}
                systemPrompt={systemPrompt}
                onInsertVariable={handleInsertVariable}
              />
            </div>
          </div>
        </TabsContent>

        {/* Tab 2: Version Timeline + Side-by-Side Diff + Rollback */}
        <TabsContent value="versions" className="pt-2">
          <VersionDiffViewer
            versions={prompt.versions}
            rollingBack={rollingBack}
            onRollback={handleRollback}
            onLoadIntoEditor={(ver) => {
              hydrateDraftFromVersion(ver);
              setChangelog(`基于 v${ver.versionNumber} 修改`);
              setActiveTab("editor");
              toast({
                title: `已将 v${ver.versionNumber} 载入编辑器`,
                variant: "default",
              });
            }}
          />
        </TabsContent>

        {/* Tab 3: Visual Media + Structured Tags + Presets */}
        <TabsContent value="assets" className="space-y-4 pt-2">
          {mediaSrc && (
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="flex items-center gap-2 text-sm">
                  {prompt.modality === "VIDEO" ? (
                    <Film className="h-4 w-4 text-muted-foreground" />
                  ) : (
                    <ImageIcon className="h-4 w-4 text-muted-foreground" />
                  )}
                  最新绑定参考素材
                </CardTitle>
              </CardHeader>
              <CardContent>
                {prompt.modality === "VIDEO" ? (
                  <video
                    src={mediaSrc}
                    poster={thumbSrc}
                    controls
                    playsInline
                    className="max-h-[300px] w-full rounded-lg bg-black object-contain"
                  />
                ) : (
                  <img
                    src={mediaSrc}
                    alt={prompt.title}
                    className="max-h-[300px] w-full rounded-lg border border-border/80 object-contain"
                  />
                )}
              </CardContent>
            </Card>
          )}

          {structuredEntries.length > 0 && (
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-sm">结构化视觉标签</CardTitle>
              </CardHeader>
              <CardContent className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
                {structuredEntries.map(([key, value]) => (
                  <div
                    key={key}
                    className="rounded-lg border border-border/75 bg-secondary/20 p-3"
                  >
                    <div className="flex items-center justify-between">
                      <span className="text-[11px] font-medium text-muted-foreground">
                        {STRUCTURED_TAG_LABELS[key] ?? key}
                      </span>
                      <CopyButton text={value} label="复制" />
                    </div>
                    <p className="mt-1 text-xs leading-relaxed text-foreground">
                      {value}
                    </p>
                  </div>
                ))}
              </CardContent>
            </Card>
          )}

          {presetEntries.length > 0 && (
            <Card>
              <CardHeader className="pb-3">
                <CardTitle className="text-sm">目标平台预设</CardTitle>
              </CardHeader>
              <CardContent className="space-y-3">
                {presetEntries.map(([key, value]) => (
                  <div key={key} className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <span className="text-xs font-medium text-foreground">
                        {TARGET_PRESET_LABELS[key] ?? key}
                      </span>
                      <CopyButton text={value} label="复制预设" />
                    </div>
                    <div className="rounded-lg border border-border/80 bg-secondary/30 p-3 font-mono text-xs leading-relaxed whitespace-pre-wrap">
                      {value}
                    </div>
                  </div>
                ))}
              </CardContent>
            </Card>
          )}

          {!mediaSrc &&
            structuredEntries.length === 0 &&
            presetEntries.length === 0 && (
              <Card className="border-dashed p-10 text-center text-xs text-muted-foreground">
                当前最新版本未绑定参考素材或结构化反推标签。
              </Card>
            )}
        </TabsContent>
      </Tabs>

      <Dialog
        open={deleteConfirmOpen}
        onOpenChange={(open) => !deletingPrompt && setDeleteConfirmOpen(open)}
      >
        <DialogContent
          data-testid="delete-prompt-confirm-dialog"
          className="max-w-sm"
        >
          <DialogHeader>
            <DialogTitle>确认删除提示词？</DialogTitle>
            <DialogDescription>
              将永久删除提示词「{prompt.title}」及其全部 {prompt.versions.length} 个历史版本，此操作无法撤销。
            </DialogDescription>
          </DialogHeader>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={deletingPrompt}
              onClick={() => setDeleteConfirmOpen(false)}
            >
              取消
            </Button>
            <Button
              type="button"
              variant="destructive"
              disabled={deletingPrompt}
              onClick={() => void handleDeletePrompt()}
              data-testid="confirm-delete-prompt-btn"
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
