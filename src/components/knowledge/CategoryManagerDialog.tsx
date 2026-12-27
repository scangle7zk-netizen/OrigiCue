import * as React from "react";
import {
  ArrowDown,
  ArrowUp,
  FolderCog,
  Loader2,
  Pencil,
  Plus,
  Trash2,
} from "lucide-react";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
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
import { useToast } from "@/hooks/use-toast";
import { formatIpcError, ipc } from "@/lib/ipc";
import {
  KNOWLEDGE_CATEGORY_COLORS,
  KNOWLEDGE_CATEGORY_ICON_OPTIONS,
} from "@/lib/knowledge";
import { cn } from "@/lib/utils";
import type { KnowledgeCategory } from "@/types";

export interface CategoryManagerDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  categories: KnowledgeCategory[];
  onChanged: () => Promise<void>;
}

export function CategoryManagerDialog({
  open,
  onOpenChange,
  categories,
  onChanged,
}: CategoryManagerDialogProps) {
  const { toast } = useToast();
  const [editingId, setEditingId] = React.useState<string | null>(null);
  const [name, setName] = React.useState("");
  const [color, setColor] = React.useState<string>(KNOWLEDGE_CATEGORY_COLORS[0]);
  const [icon, setIcon] = React.useState<string>("folder");
  const [saving, setSaving] = React.useState(false);
  const [busyId, setBusyId] = React.useState<string | null>(null);

  const resetForm = () => {
    setEditingId(null);
    setName("");
    setColor(KNOWLEDGE_CATEGORY_COLORS[0]);
    setIcon("folder");
  };

  React.useEffect(() => {
    if (!open) resetForm();
  }, [open]);

  const startEdit = (cat: KnowledgeCategory) => {
    setEditingId(cat.id);
    setName(cat.name);
    setColor(cat.color || KNOWLEDGE_CATEGORY_COLORS[0]);
    setIcon(cat.icon || "folder");
  };

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = name.trim();
    if (!trimmed) return;
    setSaving(true);
    try {
      await ipc.upsertKnowledgeCategory({
        id: editingId ?? undefined,
        name: trimmed,
        icon,
        color,
      });
      await onChanged();
      toast({
        title: editingId ? `已更新分类「${trimmed}」` : `已新建分类「${trimmed}」`,
        variant: "success",
      });
      resetForm();
    } catch (err) {
      toast({
        title: "保存分类失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setSaving(false);
    }
  };

  const handleMove = async (index: number, direction: -1 | 1) => {
    const targetIndex = index + direction;
    if (targetIndex < 0 || targetIndex >= categories.length) return;
    const ids = categories.map((c) => c.id);
    const moved = ids[index];
    const swapped = ids[targetIndex];
    if (!moved || !swapped) return;
    ids[index] = swapped;
    ids[targetIndex] = moved;

    setBusyId(moved);
    try {
      await ipc.reorderKnowledgeCategories(ids);
      await onChanged();
    } catch (err) {
      toast({
        title: "调整分类排序失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBusyId(null);
    }
  };

  const handleDelete = async (cat: KnowledgeCategory) => {
    setBusyId(cat.id);
    try {
      await ipc.deleteKnowledgeCategory(cat.id);
      if (editingId === cat.id) resetForm();
      await onChanged();
      toast({
        title: `已删除分类「${cat.name}」`,
        description: "该分类下的原有条目已安全保留并归为「未分类」。",
        variant: "success",
      });
    } catch (err) {
      toast({
        title: "删除分类失败",
        description: formatIpcError(err),
        variant: "error",
      });
    } finally {
      setBusyId(null);
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        data-testid="category-manager-dialog"
        className="max-h-[88vh] max-w-lg overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <FolderCog className="h-4 w-4 text-muted-foreground" />
            管理知识库分类
          </DialogTitle>
          <DialogDescription>
            自定义分类名称、颜色、图标与排序；删除任意分类时，所属条目会自动归入「未分类」，绝不会删除条目。
          </DialogDescription>
        </DialogHeader>

        {/* Create / Edit Form */}
        <form
          onSubmit={(e) => void handleSave(e)}
          className="space-y-3 rounded-lg border border-border/80 bg-secondary/20 p-3.5"
        >
          <div className="space-y-1.5">
            <Label htmlFor="category-name-input">
              {editingId ? "编辑分类名称" : "新增分类名称"}
            </Label>
            <div className="flex gap-2">
              <Input
                id="category-name-input"
                data-testid="category-name-input"
                value={name}
                onChange={(e) => setName(e.target.value)}
                placeholder="例如：行业洞察 / 读书笔记"
                className="h-8 flex-1 text-xs"
              />
              <Button
                type="submit"
                size="sm"
                disabled={saving || !name.trim()}
                data-testid="category-save-btn"
                className="h-8 gap-1 px-3 text-xs"
              >
                {saving ? (
                  <Loader2 className="h-3.5 w-3.5 animate-spin" />
                ) : (
                  <Plus className="h-3.5 w-3.5" />
                )}
                {editingId ? "更新" : "添加"}
              </Button>
              {editingId && (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={resetForm}
                  className="h-8 px-2 text-xs"
                >
                  取消
                </Button>
              )}
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div className="space-y-1.5">
              <Label className="text-[11px]">标记颜色</Label>
              <div className="flex flex-wrap gap-1.5">
                {KNOWLEDGE_CATEGORY_COLORS.map((hex) => (
                  <button
                    key={hex}
                    type="button"
                    onClick={() => setColor(hex)}
                    aria-label={`选择颜色 ${hex}`}
                    className={cn(
                      "h-5 w-5 rounded-full border-2 transition-transform",
                      color === hex
                        ? "scale-110 border-foreground"
                        : "border-transparent"
                    )}
                    style={{ backgroundColor: hex }}
                  />
                ))}
              </div>
            </div>

            <div className="space-y-1.5">
              <Label className="text-[11px]">图标样式</Label>
              <div className="flex flex-wrap gap-1">
                {KNOWLEDGE_CATEGORY_ICON_OPTIONS.map((opt) => (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => setIcon(opt.value)}
                    className={cn(
                      "rounded border px-2 py-0.5 text-[10px] transition-colors",
                      icon === opt.value
                        ? "border-primary bg-accent text-accent-foreground"
                        : "border-border bg-background text-muted-foreground hover:text-foreground"
                    )}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>
          </div>
        </form>

        {/* Existing Categories List */}
        <div className="space-y-2" data-testid="category-manager-list">
          {categories.map((cat, index) => (
            <div
              key={cat.id}
              data-testid={`category-row-${cat.id}`}
              className="flex items-center justify-between gap-2 rounded-lg border border-border/80 bg-card px-3 py-2"
            >
              <div className="flex min-w-0 items-center gap-2">
                <span
                  className="h-2.5 w-2.5 shrink-0 rounded-full"
                  style={{ backgroundColor: cat.color || "#6366f1" }}
                />
                <span className="truncate text-xs font-medium text-foreground">
                  {cat.name}
                </span>
                <Badge variant="secondary" className="font-mono text-[10px]">
                  {cat.itemCount}
                </Badge>
                {cat.builtin && (
                  <Badge variant="outline" className="text-[10px]">
                    默认
                  </Badge>
                )}
              </div>

              <div className="flex shrink-0 items-center gap-0.5">
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  disabled={index === 0 || busyId === cat.id}
                  onClick={() => void handleMove(index, -1)}
                  aria-label={`上移 ${cat.name}`}
                  className="h-7 w-7 text-muted-foreground"
                >
                  <ArrowUp className="h-3.5 w-3.5" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  disabled={index === categories.length - 1 || busyId === cat.id}
                  onClick={() => void handleMove(index, 1)}
                  aria-label={`下移 ${cat.name}`}
                  className="h-7 w-7 text-muted-foreground"
                >
                  <ArrowDown className="h-3.5 w-3.5" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  onClick={() => startEdit(cat)}
                  aria-label={`编辑 ${cat.name}`}
                  className="h-7 w-7 text-muted-foreground hover:text-foreground"
                >
                  <Pencil className="h-3.5 w-3.5" />
                </Button>
                <Button
                  type="button"
                  variant="ghost"
                  size="icon"
                  disabled={busyId === cat.id}
                  onClick={() => void handleDelete(cat)}
                  data-testid={`delete-category-btn-${cat.id}`}
                  aria-label={`删除 ${cat.name}`}
                  className="h-7 w-7 text-muted-foreground hover:text-destructive"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </Button>
              </div>
            </div>
          ))}
        </div>

        <Alert className="py-2">
          <AlertDescription className="text-[11px]">
            删除分类不会删除该分类下的任何知识条目，所有条目将自动归入「未分类」。
          </AlertDescription>
        </Alert>

        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onOpenChange(false)}
          >
            完成
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
