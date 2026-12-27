import * as React from "react";
import { AlertCircle, Check, Copy } from "lucide-react";
import { Button, type ButtonProps } from "@/components/ui/button";
import { copyTextToClipboard } from "@/lib/clipboard";
import { cn } from "@/lib/utils";

export interface CopyButtonProps
  extends Omit<ButtonProps, "onClick" | "children"> {
  text: string;
  label?: string;
  copiedLabel?: string;
  compact?: boolean;
  onCopied?: (ok: boolean) => void;
}

export function CopyButton({
  text,
  label = "复制",
  copiedLabel = "已复制",
  compact = true,
  onCopied,
  className,
  variant = "ghost",
  disabled,
  ...props
}: CopyButtonProps) {
  const [status, setStatus] = React.useState<"idle" | "copied" | "failed">(
    "idle"
  );
  const timerRef = React.useRef<number | null>(null);

  React.useEffect(() => {
    return () => {
      if (timerRef.current !== null) {
        window.clearTimeout(timerRef.current);
      }
    };
  }, []);

  const handleCopy = async () => {
    if (!text) return;
    const ok = await copyTextToClipboard(text);
    setStatus(ok ? "copied" : "failed");
    onCopied?.(ok);
    if (timerRef.current !== null) {
      window.clearTimeout(timerRef.current);
    }
    timerRef.current = window.setTimeout(() => setStatus("idle"), 1800);
  };

  return (
    <Button
      type="button"
      variant={variant}
      size="sm"
      disabled={disabled || !text}
      onClick={() => void handleCopy()}
      className={cn(
        compact
          ? "h-7 gap-1 px-2 text-xs text-muted-foreground hover:text-foreground"
          : "h-8 gap-1.5 px-2.5 text-xs",
        className
      )}
      {...props}
    >
      {status === "copied" ? (
        <>
          <Check className="h-3.5 w-3.5 text-emerald-600 dark:text-emerald-400" />
          <span className="text-emerald-700 dark:text-emerald-300">
            {copiedLabel}
          </span>
        </>
      ) : status === "failed" ? (
        <>
          <AlertCircle className="h-3.5 w-3.5 text-destructive" />
          <span className="text-destructive">复制失败</span>
        </>
      ) : (
        <>
          <Copy className="h-3.5 w-3.5" />
          <span>{label}</span>
        </>
      )}
    </Button>
  );
}
