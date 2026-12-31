import * as React from "react";
import {
  ExternalLink,
  Minus,
  Plus,
  Star,
  X,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { cn } from "@/lib/utils";
import type { BoardFieldDef, BoardFieldValue } from "@/types";

export interface BoardFieldInputProps {
  field: BoardFieldDef;
  value: BoardFieldValue | undefined;
  onChange: (next: BoardFieldValue) => void;
  onOpenExternalUrl?: (url: string) => void;
  compact?: boolean;
}

export function BoardFieldInput({
  field,
  value,
  onChange,
  onOpenExternalUrl,
  compact = false,
}: BoardFieldInputProps) {
  const [multiDraft, setMultiDraft] = React.useState("");

  if (field.fieldType === "select") {
    const strVal = typeof value === "string" ? value : "";
    return (
      <Select
        value={strVal || "__NONE__"}
        onValueChange={(v) => onChange(v === "__NONE__" ? null : v)}
      >
        <SelectTrigger
          data-testid={`field-input-${field.id}`}
          className={cn(compact ? "h-7 text-[11px]" : "h-9 text-xs")}
        >
          <SelectValue placeholder={`选择${field.name}`} />
        </SelectTrigger>
        <SelectContent>
          <SelectItem value="__NONE__">未设置</SelectItem>
          {field.options.map((opt) => (
            <SelectItem key={opt.value} value={opt.value}>
              <span className="inline-flex items-center gap-1.5">
                <span
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: opt.color || "#6366f1" }}
                />
                {opt.label}
              </span>
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    );
  }

  if (field.fieldType === "counter") {
    const numVal =
      typeof value === "number" && Number.isFinite(value)
        ? Math.max(0, Math.round(value))
        : 0;
    const maxVal = field.counterMax ?? null;
    const updateCount = (next: number) => {
      const clamped = Math.max(
        0,
        maxVal !== null ? Math.min(maxVal, next) : next
      );
      onChange(clamped);
    };

    return (
      <div
        data-testid={`field-input-${field.id}`}
        className="flex items-center gap-1.5"
      >
        <Button
          type="button"
          variant="outline"
          size="icon"
          disabled={numVal <= 0}
          onClick={() => updateCount(numVal - 1)}
          aria-label={`${field.name} 减一`}
          className={compact ? "h-6 w-6" : "h-8 w-8"}
        >
          <Minus className="h-3 w-3" />
        </Button>
        <Input
          type="number"
          min={0}
          max={maxVal ?? undefined}
          value={numVal}
          onChange={(e) => updateCount(Number(e.target.value) || 0)}
          className={cn(
            "w-20 text-center font-mono",
            compact ? "h-6 text-[11px]" : "h-8 text-xs"
          )}
        />
        <Button
          type="button"
          variant="outline"
          size="icon"
          disabled={maxVal !== null && numVal >= maxVal}
          onClick={() => updateCount(numVal + 1)}
          aria-label={`${field.name} 加一`}
          className={compact ? "h-6 w-6" : "h-8 w-8"}
        >
          <Plus className="h-3 w-3" />
        </Button>
        {(field.counterUnit || maxVal !== null) && (
          <span className="text-[11px] text-muted-foreground">
            {maxVal !== null ? `/ ${maxVal} ` : ""}
            {field.counterUnit ?? ""}
          </span>
        )}
      </div>
    );
  }

  if (field.fieldType === "rating") {
    const ratingMax = field.ratingMax === 10 ? 10 : 5;
    const current =
      typeof value === "number" && Number.isFinite(value)
        ? Math.max(0, Math.min(ratingMax, value))
        : 0;

    return (
      <div
        data-testid={`field-input-${field.id}`}
        className="flex flex-wrap items-center gap-1"
      >
        {Array.from({ length: ratingMax }, (_, idx) => {
          const score = idx + 1;
          const active = score <= current;
          return (
            <button
              key={score}
              type="button"
              onClick={() => onChange(current === score ? 0 : score)}
              aria-label={`评分 ${score} 分`}
              className="rounded p-0.5 transition-transform hover:scale-110"
            >
              <Star
                className={cn(
                  ratingMax === 10 ? "h-3.5 w-3.5" : "h-4 w-4",
                  active
                    ? "fill-amber-400 text-amber-500"
                    : "text-muted-foreground/45"
                )}
              />
            </button>
          );
        })}
        <span className="ml-1 font-mono text-[11px] text-muted-foreground">
          {current > 0 ? `${current}/${ratingMax}` : "未评分"}
        </span>
      </div>
    );
  }

  if (field.fieldType === "multiselect") {
    const list = Array.isArray(value)
      ? value.filter((v): v is string => typeof v === "string")
      : [];

    const addTag = (raw: string) => {
      const trimmed = raw.trim();
      if (!trimmed || list.includes(trimmed)) return;
      onChange([...list, trimmed]);
    };

    const removeTag = (tag: string) => {
      onChange(list.filter((t) => t !== tag));
    };

    return (
      <div data-testid={`field-input-${field.id}`} className="space-y-2">
        <div className="flex flex-wrap gap-1">
          {list.map((tag) => (
            <Badge
              key={tag}
              variant="secondary"
              className="gap-1 px-2 py-0.5 text-[11px]"
            >
              <span>{tag}</span>
              <button
                type="button"
                onClick={() => removeTag(tag)}
                aria-label={`移除 ${tag}`}
                className="hover:text-destructive"
              >
                <X className="h-3 w-3" />
              </button>
            </Badge>
          ))}
        </div>

        {field.options.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {field.options.map((opt) => {
              const selected = list.includes(opt.label) || list.includes(opt.value);
              return (
                <button
                  key={opt.value}
                  type="button"
                  onClick={() =>
                    selected ? removeTag(opt.label) : addTag(opt.label)
                  }
                  className={cn(
                    "rounded-full border px-2 py-0.5 text-[10px] transition-colors",
                    selected
                      ? "border-primary bg-accent text-accent-foreground"
                      : "border-border text-muted-foreground hover:text-foreground"
                  )}
                >
                  + {opt.label}
                </button>
              );
            })}
          </div>
        )}

        <div className="flex gap-1.5">
          <Input
            value={multiDraft}
            onChange={(e) => setMultiDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") {
                e.preventDefault();
                addTag(multiDraft);
                setMultiDraft("");
              }
            }}
            placeholder={field.placeholder || "输入标签后按回车添加..."}
            className="h-8 flex-1 text-xs"
          />
          <Button
            type="button"
            variant="outline"
            size="sm"
            disabled={!multiDraft.trim()}
            onClick={() => {
              addTag(multiDraft);
              setMultiDraft("");
            }}
            className="h-8 px-2.5 text-xs"
          >
            添加
          </Button>
        </div>
      </div>
    );
  }

  if (field.fieldType === "date") {
    return (
      <Input
        type="date"
        data-testid={`field-input-${field.id}`}
        value={typeof value === "string" ? value : ""}
        onChange={(e) => onChange(e.target.value || null)}
        className="h-9 font-mono text-xs"
      />
    );
  }

  if (field.fieldType === "textarea") {
    return (
      <Textarea
        data-testid={`field-input-${field.id}`}
        value={typeof value === "string" ? value : ""}
        onChange={(e) => onChange(e.target.value || null)}
        rows={3}
        placeholder={field.placeholder || `输入${field.name}...`}
        className="text-xs leading-relaxed"
      />
    );
  }

  if (field.fieldType === "url") {
    const urlStr = typeof value === "string" ? value : "";
    const isHttp = /^https?:\/\//i.test(urlStr.trim());
    return (
      <div className="flex gap-1.5">
        <Input
          type="url"
          data-testid={`field-input-${field.id}`}
          value={urlStr}
          onChange={(e) => onChange(e.target.value || null)}
          placeholder={field.placeholder || "https://..."}
          className="h-9 flex-1 font-mono text-xs"
        />
        {isHttp && onOpenExternalUrl && (
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => onOpenExternalUrl(urlStr.trim())}
            className="h-9 shrink-0 gap-1 px-2.5 text-xs"
            title="在默认浏览器打开链接"
          >
            <ExternalLink className="h-3.5 w-3.5" />
            打开
          </Button>
        )}
      </div>
    );
  }

  // Default: text
  return (
    <Input
      data-testid={`field-input-${field.id}`}
      value={typeof value === "string" ? value : ""}
      onChange={(e) => onChange(e.target.value || null)}
      placeholder={field.placeholder || `输入${field.name}...`}
      className="h-9 text-xs"
    />
  );
}
