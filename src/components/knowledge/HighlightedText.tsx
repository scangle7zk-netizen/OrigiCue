import * as React from "react";
import { highlightTextSegments } from "@/lib/knowledge";

export interface HighlightedTextProps {
  text: string;
  query?: string;
  className?: string;
}

export function HighlightedText({
  text,
  query = "",
  className,
}: HighlightedTextProps) {
  const segments = React.useMemo(
    () => highlightTextSegments(text, query),
    [text, query]
  );

  if (segments.length === 0) return null;

  return (
    <span className={className}>
      {segments.map((seg, idx) =>
        seg.match ? (
          <mark
            key={idx}
            data-testid="search-highlight"
            className="rounded-sm bg-amber-300/65 px-0.5 text-foreground dark:bg-amber-400/35"
          >
            {seg.text}
          </mark>
        ) : (
          <React.Fragment key={idx}>{seg.text}</React.Fragment>
        )
      )}
    </span>
  );
}
