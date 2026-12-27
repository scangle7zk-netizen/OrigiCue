import * as React from "react";
import { Cpu, Loader2, Plus } from "lucide-react";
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
  DEFAULT_GEMINI_MODEL,
  PROVIDER_KIND_LABELS,
  SUGGESTED_GEMINI_MODELS,
  type ProviderConfig,
  type ProviderKind,
} from "@/types";

export interface ProviderEditorDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  editingProvider?: ProviderConfig | null;
  enableExperimentalCliBridge: boolean;
  onSaved: (provider: ProviderConfig) => void;
}

const CUSTOM_PROVIDER_KINDS: ProviderKind[] = [
  "openai_compatible",
  "gemini",
  "anthropic",
  "cli_bridge",
];

export function ProviderEditorDialog({
  open,
  onOpenChange,
  editingProvider = null,
  enableExperimentalCliBridge,
  onSaved,
}: ProviderEditorDialogProps) {
  const { toast } = useToast();
  const isEditing = Boolean(editingProvider);

  const [name, setName] = React.useState("");
  const [kind, setKind] = React.useState<ProviderKind>("openai_compatible");
  const [enabled, setEnabled] = React.useState(true);
  const [baseUrl, setBaseUrl] = React.useState("https://api.openai.com/v1");
  const [defaultModel, setDefaultModel] = React.useState("gpt-4o-mini");
  const [modelsText, setModelsText] = React.useState("gpt-4o-mini, gpt-4o");
  const [timeoutSec, setTimeoutSec] = React.useState("60");
  const [cliCommand, setCliCommand] = React.useState("");
  const [cliArgsText, setCliArgsText] = React.useState("");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open) return;
    if (editingProvider) {
      setName(editingProvider.name);
      setKind(editingProvider.kind);
      setEnabled(editingProvider.enabled);
      setBaseUrl(editingProvider.baseUrl ?? "");
      setDefaultModel(editingProvider.defaultModel);
      setModelsText(editingProvider.availableModels.join(", "));
      setTimeoutSec(String(editingProvider.timeoutSec || 60));
      setCliCommand(editingProvider.cliCommand ?? "");
      setCliArgsText((editingProvider.cliArgsTemplate ?? []).join("\n"));
    } else {
      setName("");
      setKind("openai_compatible");
      setEnabled(true);
      setBaseUrl("https://api.openai.com/v1");
      setDefaultModel("gpt-4o-mini");
      setModelsText("gpt-4o-mini, gpt-4o");
      setTimeoutSec("60");
      setCliCommand("");
      setCliArgsText("");
    }
  }, [open, editingProvider]);

  const handleKindChange = (nextKind: ProviderKind) => {
    setKind(nextKind);
    if (isEditing) return;
    if (nextKind === "gemini") {
      setBaseUrl("https://generativelanguage.googleapis.com");
      setDefaultModel(DEFAULT_GEMINI_MODEL);
      setModelsText(SUGGESTED_GEMINI_MODELS.map((m) => m.id).join(", "));
    } else if (nextKind === "anthropic") {
      setBaseUrl("https://api.anthropic.com");
      setDefaultModel("claude-sonnet-4-20250514");
      setModelsText("claude-sonnet-4-20250514, claude-3-7-sonnet-latest");
    } else if (nextKind === "openai_compatible") {
      setBaseUrl("https://api.openai.com/v1");
      setDefaultModel("gpt-4o-mini");
      setModelsText("gpt-4o-mini, gpt-4o");
    } else if (nextKind === "cli_bridge") {
      setBaseUrl("");
      setDefaultModel("local-cli");
      setModelsText("local-cli");
    }
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) {
      toast({ title: "请输入 Provider 名称", variant: "warning" });
      return;
    }
    if (!defaultModel.trim()) {
      toast({ title: "请输入默认模型标识", variant: "warning" });
      return;
    }

    setSaving(true);
    try {
      const parsedModels = parseCommaTags(modelsText);
      if (!parsedModels.includes(defaultModel.trim())) {
        parsedModels.unshift(defaultModel.trim());
      }
      const parsedTimeout = Math.max(5, Math.min(300, Number(timeoutSec) || 60));
      const parsedCliArgs = cliArgsText
        .split("\n")
        .map((line) => line.trim())
        .filter((line) => line.length > 0);

      const saved = await ipc.upsertProvider({
        id: editingProvider?.id,
        name: name.trim(),
        kind,
        enabled,
        baseUrl: baseUrl.trim() || null,
        defaultModel: defaultModel.trim(),
        availableModels: parsedModels,
        timeoutSec: parsedTimeout,
        cliCommand: kind === "cli_bridge" ? cliCommand.trim() || null : null,
        cliArgsTemplate:
          kind === "cli_bridge" && parsedCliArgs.length > 0
            ? parsedCliArgs
            : null,
      });

      toast({
        title: isEditing
          ? `已更新 Provider「${saved.name}」`
          : `已添加 Provider「${saved.name}」`,
        variant: "success",
      });
      onSaved(saved);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "保存 Provider 失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  const availableKinds = CUSTOM_PROVIDER_KINDS.filter(
    (k) => k !== "cli_bridge" || enableExperimentalCliBridge || kind === "cli_bridge"
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="provider-editor-dialog"
        className="max-h-[90vh] max-w-lg overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            {isEditing ? (
              <Cpu className="h-4 w-4 text-muted-foreground" />
            ) : (
              <Plus className="h-4 w-4 text-muted-foreground" />
            )}
            {isEditing ? `配置 Provider：${editingProvider?.name}` : "添加自定义 Provider"}
          </DialogTitle>
          <DialogDescription>
            API Key 请在保存后于主列表通过 Windows 凭据管理器安全录入，本表单不保存任何密钥。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-3.5">
          <div className="space-y-1.5">
            <Label htmlFor="provider-name-input">显示名称</Label>
            <Input
              id="provider-name-input"
              data-testid="provider-name-input"
              value={name}
              onChange={(e) => setName(e.target.value)}
              placeholder="例如：硅基流动 / 本地 Ollama / 个人中转"
              required
              className="h-9 text-xs"
            />
          </div>

          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="provider-kind-select">接口协议类型</Label>
              <Select
                value={kind}
                onValueChange={(v) => handleKindChange(v as ProviderKind)}
                disabled={Boolean(editingProvider?.builtin)}
              >
                <SelectTrigger id="provider-kind-select" className="h-9 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {(editingProvider?.builtin
                    ? [editingProvider.kind]
                    : availableKinds
                  ).map((k) => (
                    <SelectItem key={k} value={k}>
                      {PROVIDER_KIND_LABELS[k]}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="provider-timeout-input">请求超时（秒）</Label>
              <Input
                id="provider-timeout-input"
                type="number"
                min={5}
                max={300}
                value={timeoutSec}
                onChange={(e) => setTimeoutSec(e.target.value)}
                className="h-9 font-mono text-xs"
              />
            </div>
          </div>

          {kind !== "mock" &&
            kind !== "clipboard_bridge" &&
            kind !== "cli_bridge" && (
              <div className="space-y-1.5">
                <Label htmlFor="provider-baseurl-input">API Base URL</Label>
                <Input
                  id="provider-baseurl-input"
                  data-testid="provider-baseurl-input"
                  value={baseUrl}
                  onChange={(e) => setBaseUrl(e.target.value)}
                  placeholder="https://api.openai.com/v1"
                  className="h-9 font-mono text-xs"
                />
              </div>
            )}

          <div className="space-y-1.5">
            <Label htmlFor="provider-default-model-input">默认模型 ID</Label>
            <Input
              id="provider-default-model-input"
              data-testid="provider-default-model-input"
              value={defaultModel}
              onChange={(e) => setDefaultModel(e.target.value)}
              placeholder="例如：gemini-4-hydrogen / gpt-4o-mini"
              required
              className="h-9 font-mono text-xs"
            />
          </div>

          <div className="space-y-1.5">
            <Label htmlFor="provider-models-input">
              候选模型列表（逗号分隔）
            </Label>
            <Textarea
              id="provider-models-input"
              value={modelsText}
              onChange={(e) => setModelsText(e.target.value)}
              rows={2}
              placeholder="gpt-4o-mini, gpt-4o, qwen2.5-vl-72b"
              className="font-mono text-xs"
            />
            {kind === "gemini" && (
              <div className="flex flex-wrap gap-1 pt-1">
                {SUGGESTED_GEMINI_MODELS.map((m) => (
                  <button
                    key={m.id}
                    type="button"
                    onClick={() => setDefaultModel(m.id)}
                    className="rounded border border-border bg-secondary/50 px-1.5 py-0.5 font-mono text-[10px] text-muted-foreground hover:text-foreground"
                  >
                    {m.id}
                  </button>
                ))}
              </div>
            )}
          </div>

          {kind === "cli_bridge" && (
            <div className="space-y-3 rounded-lg border border-amber-500/35 bg-amber-500/5 p-3">
              <div className="space-y-1.5">
                <Label htmlFor="provider-cli-cmd">本地可执行文件路径/名称</Label>
                <Input
                  id="provider-cli-cmd"
                  value={cliCommand}
                  onChange={(e) => setCliCommand(e.target.value)}
                  placeholder="例如：ollama 或本地授权 CLI 可执行文件"
                  className="h-9 font-mono text-xs"
                />
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="provider-cli-args">
                  参数模板（每行一个参数，避免 Shell 拼接）
                </Label>
                <Textarea
                  id="provider-cli-args"
                  value={cliArgsText}
                  onChange={(e) => setCliArgsText(e.target.value)}
                  rows={3}
                  placeholder={"run\nllava\n{{prompt}}"}
                  className="font-mono text-xs"
                />
              </div>
            </div>
          )}

          <div className="flex items-center justify-between rounded-lg border border-border/75 bg-secondary/25 px-3 py-2">
            <Label htmlFor="provider-enabled-switch" className="text-xs">
              启用该 Provider
            </Label>
            <Switch
              id="provider-enabled-switch"
              checked={enabled}
              onCheckedChange={setEnabled}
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
              disabled={saving}
              data-testid="provider-editor-submit-btn"
              className="gap-1.5"
            >
              {saving ? (
                <>
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                  保存中...
                </>
              ) : (
                "保存配置"
              )}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
