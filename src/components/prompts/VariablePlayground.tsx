import * as React from "react";
import { Braces, Eraser, Plus, Sparkles } from "lucide-react";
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
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Separator } from "@/components/ui/separator";
import { cn } from "@/lib/utils";
import {
  extractVariables,
  parseTemplateSegments,
  renderTemplate,
} from "@/lib/variables";

export type PromptFieldKey =
  | "promptEn"
  | "promptZh"
  | "systemPrompt"
  | "negativePrompt";

const FIELD_META: ReadonlyArray<{
  key: PromptFieldKey;
  label: string;
  shortLabel: string;
}> = [
  { key: "promptEn", label: "英文提示词", shortLabel: "EN" },
  { key: "promptZh", label: "中文提示词", shortLabel: "ZH" },
  { key: "systemPrompt", label: "系统提示词", shortLabel: "System" },
  { key: "negativePrompt", label: "负面提示词", shortLabel: "Neg" },
];

const SAMPLE_VARIABLES = ["主体", "风格", "光线", "场景"];

export interface VariablePlaygroundProps {
  promptEn: string;
  promptZh: string;
  negativePrompt: string;
  systemPrompt: string;
  onInsertVariable?: (field: PromptFieldKey, variableName: string) => void;
}

export function VariablePlayground({
  promptEn,
  promptZh,
  negativePrompt,
  systemPrompt,
  onInsertVariable,
}: VariablePlaygroundProps) {
  const fieldValues = React.useMemo<Record<PromptFieldKey, string>>(
    () => ({
      promptEn,
      promptZh,
      systemPrompt,
      negativePrompt,
    }),
    [promptEn, promptZh, systemPrompt, negativePrompt]
  );

  const allVariables = React.useMemo(
    () =>
      extractVariables(promptEn, promptZh, systemPrompt, negativePrompt),
    [promptEn, promptZh, systemPrompt, negativePrompt]
  );

  const perFieldVarCounts = React.useMemo(
    () => ({
      promptEn: extractVariables(promptEn).length,
      promptZh: extractVariables(promptZh).length,
      systemPrompt: extractVariables(systemPrompt).length,
      negativePrompt: extractVariables(negativePrompt).length,
    }),
    [promptEn, promptZh, systemPrompt, negativePrompt]
  );

  const [activeField, setActiveField] =
    React.useState<PromptFieldKey>("promptEn");
  const [userSelectedField, setUserSelectedField] = React.useState(false);
  const [values, setValues] = React.useState<Record<string, string>>({});

  React.useEffect(() => {
    if (userSelectedField) return;
    const withVars = FIELD_META.find((f) => perFieldVarCounts[f.key] > 0);
    if (withVars) {
      setActiveField(withVars.key);
      return;
    }
    const nonEmpty = FIELD_META.find(
      (f) => fieldValues[f.key].trim().length > 0
    );
    if (nonEmpty) {
      setActiveField(nonEmpty.key);
    }
  }, [perFieldVarCounts, fieldValues, userSelectedField]);

  const activeRawText = fieldValues[activeField] || "";
  const activeFieldVars = React.useMemo(
    () => extractVariables(activeRawText),
    [activeRawText]
  );

  const renderedText = React.useMemo(
    () => renderTemplate(activeRawText, values),
    [activeRawText, values]
  );

  const segments = React.useMemo(
    () => parseTemplateSegments(activeRawText),
    [activeRawText]
  );

  const filledCount = React.useMemo(
    () =>
      allVariables.filter((name) => (values[name] ?? "").trim().length > 0)
        .length,
    [allVariables, values]
  );

  const hasAnyFilled = React.useMemo(
    () => Object.values(values).some((v) => v.length > 0),
    [values]
  );

  return (
    <Card data-testid="variable-playground" className="border-border/85">
      <CardHeader className="pb-3">
        <div className="flex items-center justify-between gap-2">
          <CardTitle className="flex items-center gap-2 text-sm">
            <Braces className="h-4 w-4 text-muted-foreground" />
            动态变量填空表单
          </CardTitle>
          <Badge
            variant={allVariables.length > 0 ? "accent" : "secondary"}
            data-testid="variable-count-badge"
            className="font-mono text-[11px]"
          >
            {allVariables.length > 0
              ? `${filledCount} / ${allVariables.length} 已填`
              : "0 个变量"}
          </Badge>
        </div>
        <CardDescription className="text-xs">
          自动识别提示词中的{" "}
          <code className="rounded bg-secondary px-1 py-0.5 font-mono text-[11px] text-foreground">
            {"{{变量名}}"}
          </code>{" "}
          占位符，实时替换高亮并一键复制最终文本。
        </CardDescription>
      </CardHeader>

      <CardContent className="space-y-4">
        {allVariables.length > 0 ? (
          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <span className="text-[11px] font-medium text-muted-foreground">
                识别到的变量（{allVariables.length}）
              </span>
              {hasAnyFilled && (
                <Button
                  type="button"
                  variant="ghost"
                  size="sm"
                  onClick={() => setValues({})}
                  className="h-6 gap-1 px-2 text-[11px] text-muted-foreground hover:text-foreground"
                >
                  <Eraser className="h-3 w-3" />
                  清空填写
                </Button>
              )}
            </div>

            <div className="max-h-[260px] space-y-2.5 overflow-y-auto pr-1">
              {allVariables.map((varName) => {
                const inCurrentField = activeFieldVars.includes(varName);
                const val = values[varName] ?? "";
                return (
                  <div key={varName} className="space-y-1">
                    <div className="flex items-center justify-between gap-2">
                      <Label
                        htmlFor={`var-input-${varName}`}
                        className="flex items-center gap-1.5 font-mono text-xs"
                      >
                        <span className="text-foreground">{`{{${varName}}}`}</span>
                        {!inCurrentField && (
                          <span className="font-sans text-[10px] font-normal text-muted-foreground">
                            （其他字段）
                          </span>
                        )}
                      </Label>
                      {val && (
                        <span className="text-[10px] text-emerald-600 dark:text-emerald-400">
                          已替换
                        </span>
                      )}
                    </div>
                    <Input
                      id={`var-input-${varName}`}
                      data-testid={`var-input-${varName}`}
                      value={val}
                      onChange={(e) =>
                        setValues((prev) => ({
                          ...prev,
                          [varName]: e.target.value,
                        }))
                      }
                      placeholder={`输入「${varName}」的实际内容...`}
                      className="h-8 text-xs"
                    />
                  </div>
                );
              })}
            </div>
          </div>
        ) : (
          <div className="rounded-lg border border-dashed border-border bg-secondary/20 p-3.5 text-xs">
            <p className="font-medium text-foreground">
              当前提示词尚未包含动态变量
            </p>
            <p className="mt-1 text-[11px] leading-relaxed text-muted-foreground">
              在左侧编辑器中插入{" "}
              <code className="font-mono text-foreground">{"{{主体}}"}</code> 或{" "}
              <code className="font-mono text-foreground">{"{{光线}}"}</code>
              ，此处会自动生成实时填空表单。
            </p>
            {onInsertVariable && (
              <div className="mt-2.5 flex flex-wrap items-center gap-1.5">
                <span className="text-[11px] text-muted-foreground">
                  快速插入：
                </span>
                {SAMPLE_VARIABLES.map((sample) => (
                  <button
                    key={sample}
                    type="button"
                    onClick={() => onInsertVariable(activeField, sample)}
                    className="inline-flex items-center gap-0.5 rounded-md border border-border bg-background px-2 py-0.5 font-mono text-[11px] text-foreground transition-colors hover:bg-secondary"
                  >
                    <Plus className="h-2.5 w-2.5" />
                    {`{{${sample}}}`}
                  </button>
                ))}
              </div>
            )}
          </div>
        )}

        <Separator />

        {/* Live Synthesized Preview */}
        <div className="space-y-2.5">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="flex items-center gap-1.5 text-xs font-medium text-foreground">
              <Sparkles className="h-3.5 w-3.5 text-muted-foreground" />
              实时渲染预览
            </span>
            <div className="inline-flex rounded-md border border-border/80 bg-muted/60 p-0.5">
              {FIELD_META.map((field) => {
                const count = perFieldVarCounts[field.key];
                const isSelected = activeField === field.key;
                return (
                  <button
                    key={field.key}
                    type="button"
                    onClick={() => {
                      setUserSelectedField(true);
                      setActiveField(field.key);
                    }}
                    className={cn(
                      "inline-flex items-center gap-1 rounded px-2 py-0.5 text-[11px] font-medium transition-colors",
                      isSelected
                        ? "bg-background text-foreground shadow-sm"
                        : "text-muted-foreground hover:text-foreground"
                    )}
                    title={field.label}
                  >
                    <span>{field.shortLabel}</span>
                    {count > 0 && (
                      <span className="rounded-full bg-accent px-1 font-mono text-[10px] text-accent-foreground">
                        {count}
                      </span>
                    )}
                  </button>
                );
              })}
            </div>
          </div>

          <div
            data-testid="variable-preview-output"
            className="max-h-[260px] min-h-[110px] overflow-y-auto rounded-lg border border-border/80 bg-secondary/30 p-3.5 font-mono text-xs leading-relaxed text-foreground whitespace-pre-wrap break-words"
          >
            {segments.length === 0 ? (
              <span className="italic text-muted-foreground">
                当前字段暂无内容
              </span>
            ) : (
              segments.map((seg, idx) => {
                if (seg.type === "text") {
                  return <React.Fragment key={idx}>{seg.raw}</React.Fragment>;
                }
                const varName = seg.variableName ?? "";
                const filled = values[varName];
                if (filled !== undefined && filled !== "") {
                  return (
                    <mark
                      key={idx}
                      title={`已替换变量 {{${varName}}}`}
                      className="mx-0.5 inline rounded bg-accent px-1.5 py-0.5 font-medium text-accent-foreground ring-1 ring-accent-foreground/20"
                    >
                      {filled}
                    </mark>
                  );
                }
                return (
                  <span
                    key={idx}
                    title={`待填写变量 ${varName}`}
                    className="mx-0.5 inline rounded border border-dashed border-amber-500/50 bg-amber-500/10 px-1.5 py-0.5 font-mono text-[11px] font-medium text-amber-800 dark:text-amber-300"
                  >
                    {seg.raw}
                  </span>
                );
              })
            )}
          </div>

          <div className="flex items-center justify-between gap-2 pt-0.5">
            <span className="font-mono text-[11px] text-muted-foreground">
              {renderedText.length} 字符
            </span>
            <CopyButton
              text={renderedText}
              label="一键复制最终文本"
              copiedLabel="已复制最终文本"
              variant="default"
              compact={false}
              data-testid="copy-rendered-prompt-btn"
            />
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
