import * as React from "react";
import { diffLines, diffWordsWithSpace } from "diff";
import {
  ArrowLeftRight,
  GitCompare,
  History,
  Image as ImageIcon,
  Loader2,
  RotateCcw,
  SlidersHorizontal,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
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
import { cn, formatRelativeTime } from "@/lib/utils";
import type { PromptVersion } from "@/types";
import type { PromptFieldKey } from "./VariablePlayground";

interface InlineSegment {
  text: string;
  kind: "same" | "added" | "removed";
}

export interface SideBySideRow {
  key: string;
  leftLineNo: number | null;
  rightLineNo: number | null;
  leftKind: "same" | "removed" | "empty";
  rightKind: "same" | "added" | "empty";
  leftSegments: InlineSegment[];
  rightSegments: InlineSegment[];
}

const DIFF_FIELDS: ReadonlyArray<{ key: PromptFieldKey; label: string }> = [
  { key: "promptEn", label: "英文提示词" },
  { key: "promptZh", label: "中文提示词" },
  { key: "negativePrompt", label: "负面提示词" },
  { key: "systemPrompt", label: "系统提示词" },
];

function splitDiffChunkLines(value: string): string[] {
  if (!value) return [];
  const lines = value.split("\n");
  if (lines.length > 1 && lines[lines.length - 1] === "") {
    lines.pop();
  }
  return lines;
}

// eslint-disable-next-line react-refresh/only-export-components
export function buildSideBySideDiff(
  leftText: string,
  rightText: string
): { rows: SideBySideRow[]; addedCount: number; removedCount: number } {
  const parts = diffLines(leftText, rightText);
  const rows: SideBySideRow[] = [];

  let leftLineNo = 1;
  let rightLineNo = 1;
  let addedCount = 0;
  let removedCount = 0;
  let rowIndex = 0;

  let i = 0;
  while (i < parts.length) {
    const part = parts[i];
    if (!part) {
      i += 1;
      continue;
    }

    const nextPart = parts[i + 1];
    if (part.removed && nextPart?.added) {
      const removedLines = splitDiffChunkLines(part.value);
      const addedLines = splitDiffChunkLines(nextPart.value);
      const maxLen = Math.max(removedLines.length, addedLines.length);

      for (let j = 0; j < maxLen; j++) {
        const oldLine = j < removedLines.length ? (removedLines[j] ?? null) : null;
        const newLine = j < addedLines.length ? (addedLines[j] ?? null) : null;

        if (oldLine !== null && newLine !== null) {
          const wordDiff = diffWordsWithSpace(oldLine, newLine);
          const leftSegments: InlineSegment[] = [];
          const rightSegments: InlineSegment[] = [];

          for (const token of wordDiff) {
            if (token.added) {
              rightSegments.push({ text: token.value, kind: "added" });
            } else if (token.removed) {
              leftSegments.push({ text: token.value, kind: "removed" });
            } else {
              leftSegments.push({ text: token.value, kind: "same" });
              rightSegments.push({ text: token.value, kind: "same" });
            }
          }

          removedCount += 1;
          addedCount += 1;
          rows.push({
            key: `mod-${rowIndex++}`,
            leftLineNo: leftLineNo++,
            rightLineNo: rightLineNo++,
            leftKind: "removed",
            rightKind: "added",
            leftSegments,
            rightSegments,
          });
        } else if (oldLine !== null) {
          removedCount += 1;
          rows.push({
            key: `rem-${rowIndex++}`,
            leftLineNo: leftLineNo++,
            rightLineNo: null,
            leftKind: "removed",
            rightKind: "empty",
            leftSegments: [{ text: oldLine, kind: "removed" }],
            rightSegments: [],
          });
        } else if (newLine !== null) {
          addedCount += 1;
          rows.push({
            key: `add-${rowIndex++}`,
            leftLineNo: null,
            rightLineNo: rightLineNo++,
            leftKind: "empty",
            rightKind: "added",
            leftSegments: [],
            rightSegments: [{ text: newLine, kind: "added" }],
          });
        }
      }

      i += 2;
      continue;
    }

    const lines = splitDiffChunkLines(part.value);

    if (part.removed) {
      for (const line of lines) {
        removedCount += 1;
        rows.push({
          key: `rem-${rowIndex++}`,
          leftLineNo: leftLineNo++,
          rightLineNo: null,
          leftKind: "removed",
          rightKind: "empty",
          leftSegments: [{ text: line, kind: "removed" }],
          rightSegments: [],
        });
      }
    } else if (part.added) {
      for (const line of lines) {
        addedCount += 1;
        rows.push({
          key: `add-${rowIndex++}`,
          leftLineNo: null,
          rightLineNo: rightLineNo++,
          leftKind: "empty",
          rightKind: "added",
          leftSegments: [],
          rightSegments: [{ text: line, kind: "added" }],
        });
      }
    } else {
      for (const line of lines) {
        rows.push({
          key: `same-${rowIndex++}`,
          leftLineNo: leftLineNo++,
          rightLineNo: rightLineNo++,
          leftKind: "same",
          rightKind: "same",
          leftSegments: [{ text: line, kind: "same" }],
          rightSegments: [{ text: line, kind: "same" }],
        });
      }
    }

    i += 1;
  }

  return { rows, addedCount, removedCount };
}

export interface VersionDiffViewerProps {
  versions: PromptVersion[];
  rollingBack: boolean;
  onRollback: (targetVersionNumber: number, changelog?: string) => Promise<void>;
  onLoadIntoEditor?: (version: PromptVersion) => void;
}

export function VersionDiffViewer({
  versions,
  rollingBack,
  onRollback,
  onLoadIntoEditor,
}: VersionDiffViewerProps) {
  const latestVersion = versions[0] ?? null;

  const [leftVerNum, setLeftVerNum] = React.useState<number>(() =>
    versions.length >= 2
      ? (versions[1]?.versionNumber ?? 1)
      : (versions[0]?.versionNumber ?? 1)
  );
  const [rightVerNum, setRightVerNum] = React.useState<number>(
    () => versions[0]?.versionNumber ?? 1
  );
  const [activeField, setActiveField] =
    React.useState<PromptFieldKey>("promptEn");
  const [userPickedField, setUserPickedField] = React.useState(false);

  const [rollbackTarget, setRollbackTarget] =
    React.useState<PromptVersion | null>(null);
  const [rollbackNote, setRollbackNote] = React.useState("");

  React.useEffect(() => {
    if (versions.length === 0) return;
    const nums = new Set(versions.map((v) => v.versionNumber));
    if (!nums.has(rightVerNum)) {
      setRightVerNum(versions[0]?.versionNumber ?? 1);
    }
    if (!nums.has(leftVerNum)) {
      setLeftVerNum(
        versions.length >= 2
          ? (versions[1]?.versionNumber ?? 1)
          : (versions[0]?.versionNumber ?? 1)
      );
    }
  }, [versions, leftVerNum, rightVerNum]);

  const prevTopRef = React.useRef<number | null>(
    versions[0]?.versionNumber ?? null
  );
  React.useEffect(() => {
    const newest = versions[0]?.versionNumber ?? null;
    if (
      newest !== null &&
      prevTopRef.current !== null &&
      newest > prevTopRef.current
    ) {
      setLeftVerNum(prevTopRef.current);
      setRightVerNum(newest);
    }
    prevTopRef.current = newest;
  }, [versions]);

  const leftVersion = React.useMemo(
    () => versions.find((v) => v.versionNumber === leftVerNum) ?? versions[0],
    [versions, leftVerNum]
  );

  const rightVersion = React.useMemo(
    () => versions.find((v) => v.versionNumber === rightVerNum) ?? versions[0],
    [versions, rightVerNum]
  );

  const fieldChangeFlags = React.useMemo(() => {
    const flags: Record<PromptFieldKey, boolean> = {
      promptEn: false,
      promptZh: false,
      negativePrompt: false,
      systemPrompt: false,
    };
    if (!leftVersion || !rightVersion) return flags;
    for (const f of DIFF_FIELDS) {
      flags[f.key] = (leftVersion[f.key] ?? "") !== (rightVersion[f.key] ?? "");
    }
    return flags;
  }, [leftVersion, rightVersion]);

  React.useEffect(() => {
    if (userPickedField || !leftVersion || !rightVersion) return;
    const firstChanged = DIFF_FIELDS.find((f) => fieldChangeFlags[f.key]);
    if (firstChanged) {
      setActiveField(firstChanged.key);
      return;
    }
    const firstNonEmpty = DIFF_FIELDS.find(
      (f) =>
        (leftVersion[f.key] ?? "").trim().length > 0 ||
        (rightVersion[f.key] ?? "").trim().length > 0
    );
    if (firstNonEmpty) {
      setActiveField(firstNonEmpty.key);
    }
  }, [userPickedField, leftVersion, rightVersion, fieldChangeFlags]);

  const leftText = leftVersion?.[activeField] ?? "";
  const rightText = rightVersion?.[activeField] ?? "";

  const diffResult = React.useMemo(
    () => buildSideBySideDiff(leftText, rightText),
    [leftText, rightText]
  );

  const handleSwap = () => {
    setLeftVerNum(rightVerNum);
    setRightVerNum(leftVerNum);
  };

  const openRollbackDialog = (version: PromptVersion) => {
    setRollbackTarget(version);
    setRollbackNote(`回滚至 v${version.versionNumber}`);
  };

  const handleConfirmRollback = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!rollbackTarget) return;
    await onRollback(
      rollbackTarget.versionNumber,
      rollbackNote.trim() || `回滚至 v${rollbackTarget.versionNumber}`
    );
    setRollbackTarget(null);
  };

  if (versions.length === 0) {
    return (
      <Card className="border-dashed p-8 text-center text-sm text-muted-foreground">
        暂无版本历史记录。
      </Card>
    );
  }

  return (
    <div
      data-testid="version-diff-viewer"
      className="grid grid-cols-1 items-start gap-6 lg:grid-cols-12"
    >
      {/* Left: Version Timeline */}
      <Card className="lg:col-span-4">
        <CardHeader className="pb-3">
          <div className="flex items-center justify-between">
            <CardTitle className="flex items-center gap-2 text-sm">
              <History className="h-4 w-4 text-muted-foreground" />
              版本时间线
            </CardTitle>
            <Badge variant="secondary" className="font-mono text-[11px]">
              共 {versions.length} 版
            </Badge>
          </div>
          <CardDescription className="text-xs">
            选择任意两个版本进行左右 Diff 对比，或一键安全回滚（复制生成新版本号，不删除历史）。
          </CardDescription>
        </CardHeader>
        <CardContent className="max-h-[620px] space-y-2.5 overflow-y-auto pr-2">
          {versions.map((ver) => {
            const isLatest = latestVersion?.versionNumber === ver.versionNumber;
            const isLeft = leftVersion?.versionNumber === ver.versionNumber;
            const isRight = rightVersion?.versionNumber === ver.versionNumber;

            return (
              <div
                key={ver.id}
                data-testid={`version-item-v${ver.versionNumber}`}
                className={cn(
                  "rounded-lg border p-3 transition-colors",
                  isLeft || isRight
                    ? "border-foreground/40 bg-secondary/45"
                    : "border-border/75 bg-background/60 hover:border-border"
                )}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge
                      variant={isLatest ? "default" : "secondary"}
                      className="font-mono text-[11px]"
                    >
                      v{ver.versionNumber}
                    </Badge>
                    {isLatest && (
                      <Badge variant="success" className="text-[10px]">
                        当前最新
                      </Badge>
                    )}
                    {ver.mediaPath && (
                      <span
                        className="inline-flex items-center text-muted-foreground"
                        title="绑定了参考素材"
                      >
                        <ImageIcon className="h-3 w-3" />
                      </span>
                    )}
                  </div>
                  <span
                    className="shrink-0 text-[11px] text-muted-foreground"
                    title={new Date(ver.createdAt).toLocaleString("zh-CN")}
                  >
                    {formatRelativeTime(ver.createdAt)}
                  </span>
                </div>

                <p className="mt-2 text-xs leading-relaxed text-foreground">
                  {ver.changelog || "无版本变更说明"}
                </p>

                {ver.modelUsed && (
                  <p className="mt-1 font-mono text-[10px] text-muted-foreground">
                    模型：{ver.modelUsed}
                  </p>
                )}

                <div className="mt-3 flex flex-wrap items-center gap-1.5">
                  <button
                    type="button"
                    onClick={() => setLeftVerNum(ver.versionNumber)}
                    className={cn(
                      "rounded border px-2 py-0.5 text-[11px] font-medium transition-colors",
                      isLeft
                        ? "border-rose-500/40 bg-rose-500/10 text-rose-700 dark:text-rose-300"
                        : "border-border/80 text-muted-foreground hover:bg-secondary hover:text-foreground"
                    )}
                  >
                    {isLeft ? "基准 (左)" : "设为左"}
                  </button>

                  <button
                    type="button"
                    onClick={() => setRightVerNum(ver.versionNumber)}
                    className={cn(
                      "rounded border px-2 py-0.5 text-[11px] font-medium transition-colors",
                      isRight
                        ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-700 dark:text-emerald-300"
                        : "border-border/80 text-muted-foreground hover:bg-secondary hover:text-foreground"
                    )}
                  >
                    {isRight ? "对比 (右)" : "设为右"}
                  </button>

                  {onLoadIntoEditor && (
                    <button
                      type="button"
                      onClick={() => onLoadIntoEditor(ver)}
                      className="inline-flex items-center gap-1 rounded border border-border/80 px-2 py-0.5 text-[11px] text-muted-foreground transition-colors hover:bg-secondary hover:text-foreground"
                    >
                      <SlidersHorizontal className="h-2.5 w-2.5" />
                      载入
                    </button>
                  )}

                  {!isLatest && (
                    <button
                      type="button"
                      disabled={rollingBack}
                      data-testid={`rollback-v${ver.versionNumber}-btn`}
                      onClick={() => openRollbackDialog(ver)}
                      className="ml-auto inline-flex items-center gap-1 rounded border border-border px-2 py-0.5 text-[11px] font-medium text-foreground transition-colors hover:bg-secondary disabled:opacity-50"
                    >
                      <RotateCcw className="h-2.5 w-2.5" />
                      回滚
                    </button>
                  )}
                </div>
              </div>
            );
          })}
        </CardContent>
      </Card>

      {/* Right: Side-by-Side Diff Viewer */}
      <Card className="overflow-hidden lg:col-span-8">
        <CardHeader className="space-y-4 border-b border-border/80 pb-4">
          <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
            <div>
              <CardTitle className="flex items-center gap-2 text-sm">
                <GitCompare className="h-4 w-4 text-muted-foreground" />
                两版本左右 Diff 对比
              </CardTitle>
              <CardDescription className="mt-0.5 text-xs">
                红色高亮为基准版本删改内容，绿色高亮为对比版本新增内容。
              </CardDescription>
            </div>

            <div className="flex items-center gap-1.5" data-testid="diff-summary-badges">
              {diffResult.addedCount === 0 && diffResult.removedCount === 0 ? (
                <Badge variant="secondary" className="text-[11px]">
                  当前字段无差异
                </Badge>
              ) : (
                <>
                  <Badge
                    variant="outline"
                    className="border-rose-500/30 bg-rose-500/10 font-mono text-[11px] text-rose-700 dark:text-rose-300"
                  >
                    -{diffResult.removedCount} 删改行
                  </Badge>
                  <Badge
                    variant="outline"
                    className="border-emerald-500/30 bg-emerald-500/10 font-mono text-[11px] text-emerald-700 dark:text-emerald-300"
                  >
                    +{diffResult.addedCount} 新增行
                  </Badge>
                </>
              )}
            </div>
          </div>

          <div className="flex flex-col items-stretch gap-2 sm:flex-row sm:items-center">
            <div className="flex-1">
              <Select
                value={String(leftVersion?.versionNumber ?? 1)}
                onValueChange={(val) => setLeftVerNum(Number(val))}
              >
                <SelectTrigger className="h-8 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {versions.map((v) => (
                    <SelectItem
                      key={`left-${v.id}`}
                      value={String(v.versionNumber)}
                    >
                      <span className="font-mono font-medium">
                        v{v.versionNumber}
                      </span>{" "}
                      · {v.changelog || "无说明"}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>

            <Button
              type="button"
              variant="outline"
              size="icon"
              onClick={handleSwap}
              className="h-8 w-8 shrink-0 self-center"
              title="交换左右对比版本"
              aria-label="交换左右对比版本"
            >
              <ArrowLeftRight className="h-3.5 w-3.5" />
            </Button>

            <div className="flex-1">
              <Select
                value={String(rightVersion?.versionNumber ?? 1)}
                onValueChange={(val) => setRightVerNum(Number(val))}
              >
                <SelectTrigger className="h-8 text-xs">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {versions.map((v) => (
                    <SelectItem
                      key={`right-${v.id}`}
                      value={String(v.versionNumber)}
                    >
                      <span className="font-mono font-medium">
                        v{v.versionNumber}
                      </span>{" "}
                      · {v.changelog || "无说明"}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            </div>
          </div>

          {/* Field Switcher Tabs */}
          <div className="flex flex-wrap items-center gap-1.5">
            {DIFF_FIELDS.map((field) => {
              const active = activeField === field.key;
              const changed = fieldChangeFlags[field.key];
              return (
                <button
                  key={field.key}
                  type="button"
                  onClick={() => {
                    setUserPickedField(true);
                    setActiveField(field.key);
                  }}
                  className={cn(
                    "inline-flex items-center gap-1.5 rounded-md border px-2.5 py-1 text-xs font-medium transition-colors",
                    active
                      ? "border-foreground/45 bg-secondary text-foreground"
                      : "border-border/75 text-muted-foreground hover:bg-secondary/40 hover:text-foreground"
                  )}
                >
                  <span>{field.label}</span>
                  {changed && (
                    <span
                      className="h-1.5 w-1.5 rounded-full bg-amber-500"
                      title="此字段存在差异"
                    />
                  )}
                </button>
              );
            })}
          </div>
        </CardHeader>

        <CardContent className="p-0">
          {versions.length === 1 && (
            <div className="border-b border-border/75 bg-secondary/25 px-4 py-2.5 text-xs text-muted-foreground">
              当前仅有 <span className="font-mono font-medium">v1</span>{" "}
              版本；在编辑页保存新版本后，即可在此自由任选两个版本进行左右 Diff 对比。
            </div>
          )}

          {/* Column Headers */}
          <div className="grid grid-cols-1 border-b border-border/80 bg-muted/40 text-xs font-medium text-muted-foreground md:grid-cols-2 md:divide-x md:divide-border/80">
            <div className="flex items-center justify-between gap-2 px-3.5 py-2">
              <span className="flex items-center gap-1.5 truncate">
                <span className="inline-block h-2 w-2 rounded-full bg-rose-500/70" />
                <span className="font-mono text-foreground">
                  v{leftVersion?.versionNumber}
                </span>
                <span className="truncate opacity-80">
                  {leftVersion?.changelog || "基准版本"}
                </span>
              </span>
              <span className="shrink-0 text-[10px] uppercase tracking-wider opacity-70">
                旧 / 基准
              </span>
            </div>
            <div className="hidden items-center justify-between gap-2 px-3.5 py-2 md:flex">
              <span className="flex items-center gap-1.5 truncate">
                <span className="inline-block h-2 w-2 rounded-full bg-emerald-500/75" />
                <span className="font-mono text-foreground">
                  v{rightVersion?.versionNumber}
                </span>
                <span className="truncate opacity-80">
                  {rightVersion?.changelog || "对比版本"}
                </span>
              </span>
              <span className="shrink-0 text-[10px] uppercase tracking-wider opacity-70">
                新 / 对比
              </span>
            </div>
          </div>

          {!leftText && !rightText ? (
            <div className="px-6 py-14 text-center text-xs text-muted-foreground">
              所选两个版本在该字段中均为空内容。
            </div>
          ) : (
            <div
              data-testid="diff-rows-container"
              className="max-h-[520px] divide-y divide-border/50 overflow-y-auto font-mono text-xs leading-relaxed"
            >
              {diffResult.rows.map((row) => (
                <div
                  key={row.key}
                  className="grid grid-cols-1 md:grid-cols-2 md:divide-x md:divide-border/75"
                >
                  {/* Left Side */}
                  <div
                    className={cn(
                      "flex min-h-[30px] items-stretch",
                      row.leftKind === "removed" &&
                        "bg-rose-500/[0.08] dark:bg-rose-500/[0.14]",
                      row.leftKind === "empty" && "bg-muted/25"
                    )}
                  >
                    <span className="w-9 shrink-0 select-none border-r border-border/50 px-2 py-1.5 text-right text-[10px] text-muted-foreground/85">
                      {row.leftLineNo ?? ""}
                    </span>
                    <span
                      className={cn(
                        "w-5 shrink-0 select-none py-1.5 text-center text-[11px] font-semibold",
                        row.leftKind === "removed"
                          ? "text-rose-600 dark:text-rose-400"
                          : "text-transparent"
                      )}
                    >
                      {row.leftKind === "removed" ? "−" : " "}
                    </span>
                    <div className="min-w-0 flex-1 whitespace-pre-wrap break-words py-1.5 pr-3 text-foreground">
                      {row.leftSegments.map((seg, idx) => (
                        <span
                          key={idx}
                          className={cn(
                            seg.kind === "removed" &&
                              "rounded-sm bg-rose-500/25 px-0.5 text-rose-950 dark:bg-rose-500/35 dark:text-rose-100"
                          )}
                        >
                          {seg.text}
                        </span>
                      ))}
                    </div>
                  </div>

                  {/* Right Side */}
                  <div
                    className={cn(
                      "flex min-h-[30px] items-stretch border-t border-border/40 md:border-t-0",
                      row.rightKind === "added" &&
                        "bg-emerald-500/[0.08] dark:bg-emerald-500/[0.14]",
                      row.rightKind === "empty" && "bg-muted/25"
                    )}
                  >
                    <span className="w-9 shrink-0 select-none border-r border-border/50 px-2 py-1.5 text-right text-[10px] text-muted-foreground/85">
                      {row.rightLineNo ?? ""}
                    </span>
                    <span
                      className={cn(
                        "w-5 shrink-0 select-none py-1.5 text-center text-[11px] font-semibold",
                        row.rightKind === "added"
                          ? "text-emerald-600 dark:text-emerald-400"
                          : "text-transparent"
                      )}
                    >
                      {row.rightKind === "added" ? "+" : " "}
                    </span>
                    <div className="min-w-0 flex-1 whitespace-pre-wrap break-words py-1.5 pr-3 text-foreground">
                      {row.rightSegments.map((seg, idx) => (
                        <span
                          key={idx}
                          className={cn(
                            seg.kind === "added" &&
                              "rounded-sm bg-emerald-500/25 px-0.5 text-emerald-950 dark:bg-emerald-500/35 dark:text-emerald-100"
                          )}
                        >
                          {seg.text}
                        </span>
                      ))}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          )}
        </CardContent>
      </Card>

      {/* Rollback Confirmation Dialog */}
      <Dialog
        open={Boolean(rollbackTarget)}
        onOpenChange={(open) => {
          if (!open) setRollbackTarget(null);
        }}
      >
        <DialogContent data-testid="rollback-confirm-dialog" className="max-w-md">
          <DialogHeader>
            <DialogTitle className="flex items-center gap-2">
              <RotateCcw className="h-4 w-4 text-muted-foreground" />
              确认回滚至 v{rollbackTarget?.versionNumber}
            </DialogTitle>
            <DialogDescription className="text-xs leading-relaxed">
              回滚将复制{" "}
              <span className="font-mono font-medium">
                v{rollbackTarget?.versionNumber}
              </span>{" "}
              的全部提示词与素材内容并生成新版本号{" "}
              <span className="font-mono font-medium">
                v{(latestVersion?.versionNumber ?? 0) + 1}
              </span>
              ，绝不删除任何历史记录。
            </DialogDescription>
          </DialogHeader>

          <form onSubmit={(e) => void handleConfirmRollback(e)} className="space-y-4">
            <div className="space-y-1.5">
              <Label htmlFor="rollback-changelog-input">本次回滚说明</Label>
              <Input
                id="rollback-changelog-input"
                value={rollbackNote}
                onChange={(e) => setRollbackNote(e.target.value)}
                placeholder={`回滚至 v${rollbackTarget?.versionNumber ?? 1}`}
                disabled={rollingBack}
                className="h-9 text-xs"
              />
            </div>

            <DialogFooter>
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => setRollbackTarget(null)}
                disabled={rollingBack}
              >
                取消
              </Button>
              <Button
                type="submit"
                size="sm"
                disabled={rollingBack}
                data-testid="confirm-rollback-btn"
                className="gap-1.5"
              >
                {rollingBack ? (
                  <>
                    <Loader2 className="h-3.5 w-3.5 animate-spin" />
                    回滚中...
                  </>
                ) : (
                  "确认生成回滚版本"
                )}
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </div>
  );
}
