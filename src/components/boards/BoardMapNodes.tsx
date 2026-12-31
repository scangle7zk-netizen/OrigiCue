import * as React from "react";
import {
  Handle,
  NodeResizer,
  Position,
  type NodeProps,
} from "@xyflow/react";
import {
  ExternalLink,
  Folder,
  Minus,
  Plus,
  StickyNote,
} from "lucide-react";
import { getSelectOptionMeta } from "@/lib/boards";
import { toAssetSrc } from "@/lib/ipc";
import { cn } from "@/lib/utils";
import type { BoardFieldDef, BoardItem } from "@/types";

export interface ItemNodeData extends Record<string, unknown> {
  boardNodeId: string;
  item: BoardItem | null;
  fallbackLabel: string;
  primaryStatusField: BoardFieldDef | null;
  primaryCounterField: BoardFieldDef | null;
  onCycleStatus: (item: BoardItem, field: BoardFieldDef) => void;
  onDeltaCounter: (item: BoardItem, field: BoardFieldDef, delta: number) => void;
  onOpenItem: (item: BoardItem) => void;
}

export interface GroupNodeData extends Record<string, unknown> {
  boardNodeId: string;
  label: string;
  color: string;
}

export interface NoteNodeData extends Record<string, unknown> {
  boardNodeId: string;
  label: string;
  noteText: string;
  color: string;
}

export const BoardItemFlowNode = React.memo(function BoardItemFlowNode({
  data,
  selected,
}: NodeProps) {
  const nodeData = data as ItemNodeData;
  const {
    item,
    fallbackLabel,
    primaryStatusField,
    primaryCounterField,
    onCycleStatus,
    onDeltaCounter,
    onOpenItem,
  } = nodeData;

  const coverSrc = toAssetSrc(item?.coverMediaAbsolutePath);
  const statusVal =
    item && primaryStatusField
      ? item.fieldValues[primaryStatusField.id]
      : undefined;
  const statusOpt = getSelectOptionMeta(primaryStatusField, statusVal);

  const rawCount =
    item && primaryCounterField
      ? item.fieldValues[primaryCounterField.id]
      : undefined;
  const counterNum =
    typeof rawCount === "number" && Number.isFinite(rawCount)
      ? Math.max(0, Math.round(rawCount))
      : 0;

  return (
    <div
      data-testid={`map-item-node-${nodeData.boardNodeId}`}
      onDoubleClick={() => {
        if (item) onOpenItem(item);
      }}
      className={cn(
        "w-[228px] overflow-hidden rounded-xl border bg-card text-card-foreground shadow-sm transition-all",
        selected
          ? "border-primary ring-2 ring-ring/40 shadow-md"
          : "border-border/90 hover:border-foreground/35"
      )}
    >
      <Handle type="target" position={Position.Left} id="left-t" />
      <Handle type="target" position={Position.Top} id="top-t" />
      <Handle type="source" position={Position.Right} id="right-s" />
      <Handle type="source" position={Position.Bottom} id="bottom-s" />

      <div className="flex gap-2.5 p-2.5">
        {coverSrc && (
          <div className="h-16 w-12 shrink-0 overflow-hidden rounded-md border border-border/75 bg-muted/40">
            <img
              src={coverSrc}
              alt={item?.title ?? fallbackLabel}
              className="h-full w-full object-cover"
            />
          </div>
        )}

        <div className="min-w-0 flex-1 space-y-1.5">
          <div className="flex items-start justify-between gap-1">
            <h4 className="line-clamp-2 text-xs font-semibold leading-snug text-foreground">
              {item?.title || fallbackLabel || "未命名条目"}
            </h4>
            {item && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onOpenItem(item);
                }}
                aria-label="打开条目详情"
                className="nodrag shrink-0 rounded p-0.5 text-muted-foreground hover:bg-secondary hover:text-foreground"
              >
                <ExternalLink className="h-3 w-3" />
              </button>
            )}
          </div>

          {item?.subtitle && (
            <p className="truncate text-[10px] text-muted-foreground">
              {item.subtitle}
            </p>
          )}

          {/* Interactive Status Badge + Counter Controls */}
          <div className="flex flex-wrap items-center justify-between gap-1 pt-0.5">
            {item && primaryStatusField && (
              <button
                type="button"
                onClick={(e) => {
                  e.stopPropagation();
                  onCycleStatus(item, primaryStatusField);
                }}
                data-testid={`map-node-status-btn-${item.id}`}
                title="点击快速切换状态"
                className="nodrag inline-flex items-center gap-1 rounded-full border px-2 py-0.5 text-[10px] font-medium transition-opacity hover:opacity-85"
                style={{
                  borderColor: `${statusOpt?.color ?? "#64748b"}55`,
                  backgroundColor: `${statusOpt?.color ?? "#64748b"}18`,
                  color: statusOpt?.color ?? undefined,
                }}
              >
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{ backgroundColor: statusOpt?.color ?? "#64748b" }}
                />
                <span>{statusOpt?.label ?? "未设置"}</span>
              </button>
            )}

            {item && primaryCounterField && (
              <div className="nodrag inline-flex items-center gap-0.5 rounded-md border border-border/80 bg-secondary/40 px-1 py-0.5">
                <button
                  type="button"
                  disabled={counterNum <= 0}
                  onClick={(e) => {
                    e.stopPropagation();
                    onDeltaCounter(item, primaryCounterField, -1);
                  }}
                  aria-label="计数减一"
                  className="rounded p-0.5 text-muted-foreground hover:bg-background hover:text-foreground disabled:opacity-40"
                >
                  <Minus className="h-2.5 w-2.5" />
                </button>
                <span
                  data-testid={`map-node-counter-${item.id}`}
                  className="min-w-[1.25rem] text-center font-mono text-[10px] font-semibold text-foreground"
                >
                  {counterNum}
                </span>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    onDeltaCounter(item, primaryCounterField, 1);
                  }}
                  data-testid={`map-node-counter-inc-${item.id}`}
                  aria-label="计数加一"
                  className="rounded p-0.5 text-muted-foreground hover:bg-background hover:text-foreground"
                >
                  <Plus className="h-2.5 w-2.5" />
                </button>
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
});

export const BoardGroupFlowNode = React.memo(function BoardGroupFlowNode({
  data,
  selected,
}: NodeProps) {
  const nodeData = data as GroupNodeData;
  const accent = nodeData.color || "#6366f1";

  return (
    <div
      data-testid={`map-group-node-${nodeData.boardNodeId}`}
      className={cn(
        "h-full w-full rounded-2xl border-2 border-dashed transition-colors",
        selected ? "ring-2 ring-ring/40" : ""
      )}
      style={{
        borderColor: `${accent}80`,
        backgroundColor: `${accent}10`,
      }}
    >
      <NodeResizer
        isVisible={Boolean(selected)}
        minWidth={220}
        minHeight={140}
        lineStyle={{ borderColor: accent }}
        handleStyle={{
          backgroundColor: accent,
          width: 8,
          height: 8,
          borderRadius: 99,
        }}
      />
      <Handle type="target" position={Position.Left} id="left-t" />
      <Handle type="source" position={Position.Right} id="right-s" />

      <div
        className="flex items-center gap-1.5 rounded-t-[14px] px-3 py-2 text-xs font-semibold"
        style={{ color: accent }}
      >
        <Folder className="h-3.5 w-3.5 shrink-0" />
        <span className="truncate">{nodeData.label || "未命名分组"}</span>
      </div>
    </div>
  );
});

export const BoardNoteFlowNode = React.memo(function BoardNoteFlowNode({
  data,
  selected,
}: NodeProps) {
  const nodeData = data as NoteNodeData;
  const accent = nodeData.color || "#f59e0b";

  return (
    <div
      data-testid={`map-note-node-${nodeData.boardNodeId}`}
      className={cn(
        "w-[200px] rounded-xl border p-3 text-foreground shadow-sm transition-all",
        selected ? "ring-2 ring-ring/40 shadow-md" : ""
      )}
      style={{
        borderColor: `${accent}66`,
        backgroundColor: `${accent}18`,
      }}
    >
      <Handle type="target" position={Position.Left} id="left-t" />
      <Handle type="source" position={Position.Right} id="right-s" />
      <div
        className="flex items-center gap-1.5 text-[11px] font-semibold"
        style={{ color: accent }}
      >
        <StickyNote className="h-3.5 w-3.5 shrink-0" />
        <span className="truncate">{nodeData.label || "便签备注"}</span>
      </div>
      {nodeData.noteText && (
        <p className="mt-1.5 whitespace-pre-wrap text-[11px] leading-relaxed text-foreground/90">
          {nodeData.noteText}
        </p>
      )}
    </div>
  );
});
