import * as React from "react";
import {
  ArrowDown,
  ArrowUp,
  Loader2,
  Plus,
  Settings2,
  Trash2,
} from "lucide-react";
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
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Textarea } from "@/components/ui/textarea";
import { useToast } from "@/hooks/use-toast";
import {
  BOARD_COLOR_PALETTE,
  BOARD_ICON_OPTIONS,
  createEmptyFieldDef,
} from "@/lib/boards";
import { formatIpcError, ipc } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import {
  BOARD_FIELD_TYPE_LABELS,
  BOARD_VIEW_MODE_LABELS,
  type BoardDetail,
  type BoardFieldDef,
  type BoardFieldType,
  type BoardSelectOption,
  type BoardViewMode,
} from "@/types";

export interface BoardSettingsDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  board: BoardDetail | null;
  onSaved: (updated: BoardDetail) => void;
}

const ALL_FIELD_TYPES: BoardFieldType[] = [
  "select",
  "counter",
  "rating",
  "multiselect",
  "date",
  "text",
  "textarea",
  "url",
];

export function BoardSettingsDialog({
  open,
  onOpenChange,
  board,
  onSaved,
}: BoardSettingsDialogProps) {
  const { toast } = useToast();

  const [name, setName] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [icon, setIcon] = React.useState("layout");
  const [color, setColor] = React.useState<string>(BOARD_COLOR_PALETTE[0]);
  const [defaultView, setDefaultView] = React.useState<BoardViewMode>("cards");
  const [fields, setFields] = React.useState<BoardFieldDef[]>([]);
  const [newFieldType, setNewFieldType] =
    React.useState<BoardFieldType>("text");
  const [saving, setSaving] = React.useState(false);

  React.useEffect(() => {
    if (!open || !board) return;
    setName(board.name);
    setDescription(board.description);
    setIcon(board.icon || "layout");
    setColor(board.color || BOARD_COLOR_PALETTE[0]);
    setDefaultView(board.defaultView);
    setFields(
      [...board.fields]
        .sort((a, b) => a.sortOrder - b.sortOrder)
        .map((f) => ({
          ...f,
          options: f.options.map((o) => ({ ...o })),
        }))
    );
  }, [open, board]);

  const updateField = (
    fieldId: string,
    patch: Partial<BoardFieldDef>
  ) => {
    setFields((prev) =>
      prev.map((f) => {
        if (f.id === fieldId) {
          return { ...f, ...patch };
        }
        // Keep only one primary status and one primary counter field
        if (patch.isPrimaryStatus && f.isPrimaryStatus) {
          return { ...f, isPrimaryStatus: false };
        }
        if (patch.isPrimaryCounter && f.isPrimaryCounter) {
          return { ...f, isPrimaryCounter: false };
        }
        return f;
      })
    );
  };

  const addField = () => {
    setFields((prev) => [
      ...prev,
      createEmptyFieldDef(newFieldType, prev.length),
    ]);
  };

  const removeField = (fieldId: string) => {
    setFields((prev) =>
      prev
        .filter((f) => f.id !== fieldId)
        .map((f, idx) => ({ ...f, sortOrder: idx }))
    );
  };

  const moveField = (index: number, delta: -1 | 1) => {
    setFields((prev) => {
      const target = index + delta;
      if (target < 0 || target >= prev.length) return prev;
      const copy = [...prev];
      const current = copy[index];
      const swapped = copy[target];
      if (!current || !swapped) return prev;
      copy[index] = swapped;
      copy[target] = current;
      return copy.map((f, idx) => ({ ...f, sortOrder: idx }));
    });
  };

  const addSelectOption = (fieldId: string) => {
    setFields((prev) =>
      prev.map((f) => {
        if (f.id !== fieldId) return f;
        const idx = f.options.length + 1;
        const nextOpt: BoardSelectOption = {
          value: `opt_${Date.now().toString(36)}_${idx}`,
          label: `选项 ${idx}`,
          color: BOARD_COLOR_PALETTE[idx % BOARD_COLOR_PALETTE.length] ?? "#6366f1",
        };
        return { ...f, options: [...f.options, nextOpt] };
      })
    );
  };

  const updateSelectOption = (
    fieldId: string,
    optIndex: number,
    patch: Partial<BoardSelectOption>
  ) => {
    setFields((prev) =>
      prev.map((f) => {
        if (f.id !== fieldId) return f;
        return {
          ...f,
          options: f.options.map((opt, idx) =>
            idx === optIndex ? { ...opt, ...patch } : opt
          ),
        };
      })
    );
  };

  const removeSelectOption = (fieldId: string, optIndex: number) => {
    setFields((prev) =>
      prev.map((f) => {
        if (f.id !== fieldId) return f;
        return {
          ...f,
          options: f.options.filter((_, idx) => idx !== optIndex),
        };
      })
    );
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!board) return;
    if (!name.trim()) {
      toast({ title: "请输入面板名称", variant: "warning" });
      return;
    }

    const cleanedFields: BoardFieldDef[] = fields.map((f, idx) => ({
      ...f,
      name: f.name.trim() || `字段 ${idx + 1}`,
      sortOrder: idx,
      options:
        f.fieldType === "select" || f.fieldType === "multiselect"
          ? f.options
              .filter((o) => o.label.trim().length > 0)
              .map((o) => ({
                value: o.value.trim() || o.label.trim(),
                label: o.label.trim(),
                color: o.color || "#6366f1",
              }))
          : [],
    }));

    setSaving(true);
    try {
      const updated = await ipc.updateBoard(board.id, {
        name: name.trim(),
        description: description.trim(),
        icon,
        color,
        defaultView,
        fields: cleanedFields,
      });
      toast({ title: "面板设置与自定义字段已保存", variant: "success" });
      onSaved(updated);
      onOpenChange(false);
    } catch (err) {
      toast({
        title: "保存面板设置失败",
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
        data-testid="board-settings-dialog"
        className="max-h-[90vh] max-w-2xl overflow-y-auto"
      >
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2">
            <Settings2 className="h-4 w-4 text-muted-foreground" />
            面板设置与自定义字段编辑器
          </DialogTitle>
          <DialogDescription>
            自由增删改与排序 8 种字段类型；可指定一个主状态字段和一个主计数器用于顶部实时统计与导图卡片快捷操作。
          </DialogDescription>
        </DialogHeader>

        <form onSubmit={(e) => void handleSubmit(e)} className="space-y-5">
          {/* Basic Board Info */}
          <div className="space-y-3">
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="board-settings-name">面板名称</Label>
                <Input
                  id="board-settings-name"
                  data-testid="board-settings-name-input"
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  required
                  className="h-9 text-xs"
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="board-settings-default-view">默认视图</Label>
                <Select
                  value={defaultView}
                  onValueChange={(v) => setDefaultView(v as BoardViewMode)}
                >
                  <SelectTrigger
                    id="board-settings-default-view"
                    className="h-9 text-xs"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {(
                      Object.entries(BOARD_VIEW_MODE_LABELS) as Array<
                        [BoardViewMode, string]
                      >
                    ).map(([k, label]) => (
                      <SelectItem key={k} value={k}>
                        {label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="board-settings-desc">面板简介</Label>
              <Textarea
                id="board-settings-desc"
                value={description}
                onChange={(e) => setDescription(e.target.value)}
                rows={2}
                placeholder="描述这个面板用于追踪什么主题..."
                className="text-xs"
              />
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label className="text-[11px]">主题色</Label>
                <div className="flex flex-wrap gap-1.5">
                  {BOARD_COLOR_PALETTE.map((hex) => (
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
                  {BOARD_ICON_OPTIONS.map((opt) => (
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
          </div>

          <Separator />

          {/* Custom Fields Editor */}
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h4 className="text-xs font-semibold text-foreground">
                  自定义字段列表（{fields.length}）
                </h4>
                <p className="text-[11px] text-muted-foreground">
                  支持拖拽排序（上下移动）、配置选项颜色以及控制卡片外显。
                </p>
              </div>
              <div className="flex items-center gap-1.5">
                <Select
                  value={newFieldType}
                  onValueChange={(v) => setNewFieldType(v as BoardFieldType)}
                >
                  <SelectTrigger
                    data-testid="add-field-type-select"
                    className="h-8 w-28 text-xs"
                  >
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {ALL_FIELD_TYPES.map((ft) => (
                      <SelectItem key={ft} value={ft}>
                        {BOARD_FIELD_TYPE_LABELS[ft]}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={addField}
                  data-testid="add-board-field-btn"
                  className="h-8 gap-1 px-2.5 text-xs"
                >
                  <Plus className="h-3.5 w-3.5" />
                  新增字段
                </Button>
              </div>
            </div>

            <div className="space-y-2.5" data-testid="board-fields-editor-list">
              {fields.map((field, index) => (
                <div
                  key={field.id}
                  data-testid={`field-editor-row-${field.id}`}
                  className="space-y-2.5 rounded-lg border border-border/80 bg-secondary/20 p-3"
                >
                  <div className="flex flex-wrap items-center gap-2">
                    <Input
                      value={field.name}
                      onChange={(e) =>
                        updateField(field.id, { name: e.target.value })
                      }
                      placeholder="字段名称"
                      className="h-8 flex-1 min-w-[140px] text-xs font-medium"
                    />
                    <Badge variant="secondary" className="shrink-0 text-[10px]">
                      {BOARD_FIELD_TYPE_LABELS[field.fieldType]}
                    </Badge>
                    <div className="flex items-center gap-0.5">
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        disabled={index === 0}
                        onClick={() => moveField(index, -1)}
                        aria-label="上移字段"
                        className="h-7 w-7"
                      >
                        <ArrowUp className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        disabled={index === fields.length - 1}
                        onClick={() => moveField(index, 1)}
                        aria-label="下移字段"
                        className="h-7 w-7"
                      >
                        <ArrowDown className="h-3.5 w-3.5" />
                      </Button>
                      <Button
                        type="button"
                        variant="ghost"
                        size="icon"
                        onClick={() => removeField(field.id)}
                        aria-label={`删除字段 ${field.name}`}
                        className="h-7 w-7 text-muted-foreground hover:text-destructive"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </Button>
                    </div>
                  </div>

                  {/* Type-specific options */}
                  <div className="flex flex-wrap items-center gap-4 text-[11px] text-muted-foreground">
                    <label className="inline-flex cursor-pointer items-center gap-1.5">
                      <Switch
                        checked={field.showOnCard}
                        onCheckedChange={(checked) =>
                          updateField(field.id, { showOnCard: checked })
                        }
                      />
                      <span>卡片外显</span>
                    </label>

                    {field.fieldType === "select" && (
                      <label className="inline-flex cursor-pointer items-center gap-1.5">
                        <Switch
                          checked={field.isPrimaryStatus}
                          onCheckedChange={(checked) =>
                            updateField(field.id, { isPrimaryStatus: checked })
                          }
                        />
                        <span>设为主状态（统计完成率）</span>
                      </label>
                    )}

                    {field.fieldType === "counter" && (
                      <>
                        <label className="inline-flex cursor-pointer items-center gap-1.5">
                          <Switch
                            checked={field.isPrimaryCounter}
                            onCheckedChange={(checked) =>
                              updateField(field.id, {
                                isPrimaryCounter: checked,
                              })
                            }
                          />
                          <span>设为主计数器</span>
                        </label>
                        <div className="flex items-center gap-1">
                          <span>单位</span>
                          <Input
                            value={field.counterUnit ?? ""}
                            onChange={(e) =>
                              updateField(field.id, {
                                counterUnit: e.target.value || null,
                              })
                            }
                            placeholder="次/集/章"
                            className="h-7 w-16 text-[11px]"
                          />
                        </div>
                        <div className="flex items-center gap-1">
                          <span>上限</span>
                          <Input
                            type="number"
                            min={1}
                            value={field.counterMax ?? ""}
                            onChange={(e) =>
                              updateField(field.id, {
                                counterMax: e.target.value
                                  ? Math.max(1, Number(e.target.value))
                                  : null,
                              })
                            }
                            placeholder="不限"
                            className="h-7 w-16 font-mono text-[11px]"
                          />
                        </div>
                      </>
                    )}

                    {field.fieldType === "rating" && (
                      <div className="flex items-center gap-1.5">
                        <span>满分制</span>
                        <Select
                          value={String(field.ratingMax === 10 ? 10 : 5)}
                          onValueChange={(v) =>
                            updateField(field.id, {
                              ratingMax: Number(v) === 10 ? 10 : 5,
                            })
                          }
                        >
                          <SelectTrigger className="h-7 w-24 text-[11px]">
                            <SelectValue />
                          </SelectTrigger>
                          <SelectContent>
                            <SelectItem value="5">5 星制</SelectItem>
                            <SelectItem value="10">10 分制</SelectItem>
                          </SelectContent>
                        </Select>
                      </div>
                    )}
                  </div>

                  {/* Select / Multiselect Options Editor */}
                  {(field.fieldType === "select" ||
                    field.fieldType === "multiselect") && (
                    <div className="space-y-1.5 border-t border-border/60 pt-2">
                      <div className="flex items-center justify-between">
                        <span className="text-[11px] font-medium text-muted-foreground">
                          预设选项（{field.options.length}）
                        </span>
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          onClick={() => addSelectOption(field.id)}
                          className="h-6 gap-1 px-2 text-[11px]"
                        >
                          <Plus className="h-3 w-3" />
                          添加选项
                        </Button>
                      </div>
                      <div className="space-y-1.5">
                        {field.options.map((opt, optIdx) => (
                          <div
                            key={`${field.id}-opt-${optIdx}`}
                            className="flex items-center gap-1.5"
                          >
                            <input
                              type="color"
                              value={opt.color || "#6366f1"}
                              onChange={(e) =>
                                updateSelectOption(field.id, optIdx, {
                                  color: e.target.value,
                                })
                              }
                              aria-label="选项颜色"
                              className="h-7 w-7 shrink-0 cursor-pointer rounded border border-border bg-transparent p-0.5"
                            />
                            <Input
                              value={opt.label}
                              onChange={(e) =>
                                updateSelectOption(field.id, optIdx, {
                                  label: e.target.value,
                                  value: opt.value || e.target.value,
                                })
                              }
                              placeholder="选项名称"
                              className="h-7 flex-1 text-xs"
                            />
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon"
                              onClick={() => removeSelectOption(field.id, optIdx)}
                              aria-label="删除选项"
                              className="h-7 w-7 text-muted-foreground hover:text-destructive"
                            >
                              <Trash2 className="h-3 w-3" />
                            </Button>
                          </div>
                        ))}
                      </div>
                    </div>
                  )}
                </div>
              ))}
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
              disabled={saving || !name.trim()}
              data-testid="board-settings-save-btn"
              className="gap-1.5"
            >
              {saving && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
              保存面板设置
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
