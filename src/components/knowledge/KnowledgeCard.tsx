import * as React from "react";
import {
  CheckSquare,
  ClipboardList,
  ExternalLink,
  FileText,
  Film,
  Image as ImageIcon,
  Layers,
  Link2,
  Loader2,
  Pin,
  Sparkles,
  Square,
  Star,
  Undo2,
  Wand2,
} from "lucide-react";
import { HighlightedText } from "@/components/knowledge/HighlightedText";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { toAssetSrc } from "@/lib/ipc";
import { extractHostname } from "@/lib/knowledge";
import { cn, formatRelativeTime } from "@/lib/utils";
import {
  KNOWLEDGE_KIND_LABELS,
  KNOWLEDGE_STATUS_LABELS,
  type KnowledgeCategory,
  type KnowledgeItem,
  type KnowledgeItemKind,
} from "@/types";

export interface KnowledgeCardProps {
  item: KnowledgeItem;
  category?: KnowledgeCategory | null;
  viewMode: "grid" | "list";
  searchQuery?: string;
  selected: boolean;
  quickSelectActive?: boolean;
  shiftRangeEnabled?: boolean;
  organizing: boolean;
  isClipboardMode: boolean;
  onToggleSelect: (id: string, event?: React.MouseEvent) => void;
  onDragSelectStart?: (id: string, event: React.MouseEvent) => void;
  onDragSelectEnter?: (id: string) => void;
  shouldSuppressClick?: () => boolean;
  onOpenDetail: (item: KnowledgeItem) => void;
  onTogglePin: (item: KnowledgeItem) => void;
  onToggleFavorite: (item: KnowledgeItem) => void;
  onOrganize: (item: KnowledgeItem) => void;
  onUndoOrganize: (item: KnowledgeItem) => void;
  onOpenExternalUrl?: (url: string) => void;
}

function getKindIcon(kind: KnowledgeItemKind): React.ReactNode {
  switch (kind) {
    case "link":
      return <Link2 className="h-3 w-3" />;
    case "image":
      return <ImageIcon className="h-3 w-3" />;
    case "video":
      return <Film className="h-3 w-3" />;
    case "prompt":
      return <Wand2 className="h-3 w-3" />;
    case "mixed":
      return <Layers className="h-3 w-3" />;
    case "note":
    default:
      return <FileText className="h-3 w-3" />;
  }
}

export function KnowledgeCard({
  item,
  category,
  viewMode,
  searchQuery = "",
  selected,
  quickSelectActive = false,
  shiftRangeEnabled = true,
  organizing,
  isClipboardMode,
  onToggleSelect,
  onDragSelectStart,
  onDragSelectEnter,
  shouldSuppressClick,
  onOpenDetail,
  onTogglePin,
  onToggleFavorite,
  onOrganize,
  onUndoOrganize,
  onOpenExternalUrl,
}: KnowledgeCardProps) {
  const firstMedia = item.media[0] ?? null;
  const mediaSrc = toAssetSrc(
    firstMedia?.absolutePath ?? item.linkMetadata?.imageAbsolutePath
  );
  const displayTitle =
    item.title.trim() ||
    item.linkMetadata?.title?.trim() ||
    (item.sourceUrl ? extractHostname(item.sourceUrl) : "未命名灵感");
  const displayExcerpt =
    item.summary.trim() ||
    item.linkMetadata?.description?.trim() ||
    item.content.trim();

  const handleCardClick = (e: React.MouseEvent) => {
    if (shouldSuppressClick?.()) {
      e.preventDefault();
      return;
    }
    if (
      e.ctrlKey ||
      e.metaKey ||
      (shiftRangeEnabled && e.shiftKey) ||
      quickSelectActive
    ) {
      e.preventDefault();
      onToggleSelect(item.id, e);
      return;
    }
    onOpenDetail(item);
  };

  if (viewMode === "list") {
    return (
      <div
        data-testid={`knowledge-card-${item.id}`}
        data-selected={selected ? "true" : "false"}
        onMouseDown={(e) => onDragSelectStart?.(item.id, e)}
        onMouseEnter={() => onDragSelectEnter?.(item.id)}
        onClick={handleCardClick}
        className={cn(
          "group flex cursor-pointer items-center gap-3 rounded-xl border bg-card px-3.5 py-2.5 transition-all",
          quickSelectActive && "select-none",
          selected
            ? "border-primary bg-accent/25 ring-1 ring-primary/30"
            : quickSelectActive
              ? "border-border/80 hover:border-primary/60 hover:bg-accent/15"
              : "border-border/80 hover:border-foreground/30"
        )}
      >
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onToggleSelect(item.id, e);
          }}
          aria-label={selected ? "取消选择条目" : "选择条目"}
          data-testid={`knowledge-select-${item.id}`}
          className="shrink-0 text-muted-foreground hover:text-foreground"
        >
          {selected ? (
            <CheckSquare className="h-4 w-4 text-primary" />
          ) : (
            <Square
              className={cn(
                "h-4 w-4",
                quickSelectActive && "text-primary/75"
              )}
            />
          )}
        </button>

        {mediaSrc && (
          <div className="h-10 w-14 shrink-0 overflow-hidden rounded-md border border-border/75 bg-muted/40">
            {firstMedia?.mediaType === "VIDEO" ? (
              <video
                src={mediaSrc}
                muted
                className="h-full w-full object-cover"
              />
            ) : (
              <img
                src={mediaSrc}
                alt={displayTitle}
                className="h-full w-full object-cover"
              />
            )}
          </div>
        )}

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-1.5">
            {item.pinned && (
              <Pin className="h-3 w-3 shrink-0 text-amber-600 dark:text-amber-400" />
            )}
            <span className="truncate text-xs font-semibold text-foreground">
              <HighlightedText text={displayTitle} query={searchQuery} />
            </span>
            <Badge
              variant={item.status === "inbox" ? "warning" : "secondary"}
              className="shrink-0 px-1.5 py-0 text-[10px]"
            >
              {KNOWLEDGE_STATUS_LABELS[item.status]}
            </Badge>
            <Badge variant="outline" className="shrink-0 px-1.5 py-0 text-[10px]">
              {getKindIcon(item.kind)}
              {KNOWLEDGE_KIND_LABELS[item.kind]}
            </Badge>
            {item.categoryName && (
              <Badge variant="secondary" className="hidden shrink-0 px-1.5 py-0 text-[10px] sm:inline-flex">
                {category?.color && (
                  <span
                    className="h-1.5 w-1.5 rounded-full"
                    style={{ backgroundColor: category.color }}
                  />
                )}
                {item.categoryName}
              </Badge>
            )}
          </div>
          {displayExcerpt && (
            <p className="mt-0.5 truncate text-[11px] text-muted-foreground">
              <HighlightedText text={displayExcerpt} query={searchQuery} />
            </p>
          )}
        </div>

        <div
          className="flex shrink-0 items-center gap-1"
          onClick={(e) => e.stopPropagation()}
        >
          <span className="hidden text-[11px] text-muted-foreground lg:inline">
            {formatRelativeTime(item.updatedAt)}
          </span>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            disabled={organizing}
            onClick={() => onOrganize(item)}
            data-testid={`knowledge-organize-btn-${item.id}`}
            className="h-7 gap-1 px-2 text-[11px]"
          >
            {organizing ? (
              <Loader2 className="h-3 w-3 animate-spin" />
            ) : isClipboardMode ? (
              <ClipboardList className="h-3 w-3" />
            ) : (
              <Sparkles className="h-3 w-3" />
            )}
            整理
          </Button>
          {item.hasUndoSnapshot && (
            <Button
              type="button"
              variant="ghost"
              size="sm"
              onClick={() => onUndoOrganize(item)}
              data-testid={`knowledge-undo-btn-${item.id}`}
              className="h-7 gap-1 px-2 text-[11px] text-amber-700 hover:text-amber-800 dark:text-amber-300"
            >
              <Undo2 className="h-3 w-3" />
              撤销
            </Button>
          )}
          <Button
            type="button"
            variant="ghost"
            size="icon"
            onClick={() => onToggleFavorite(item)}
            aria-label={item.favorite ? "取消收藏" : "收藏"}
            className="h-7 w-7"
          >
            <Star
              className={cn(
                "h-3.5 w-3.5",
                item.favorite
                  ? "fill-amber-400 text-amber-500"
                  : "text-muted-foreground"
              )}
            />
          </Button>
        </div>
      </div>
    );
  }

  // Grid Card View
  return (
    <Card
      data-testid={`knowledge-card-${item.id}`}
      data-selected={selected ? "true" : "false"}
      onMouseDown={(e) => onDragSelectStart?.(item.id, e)}
      onMouseEnter={() => onDragSelectEnter?.(item.id)}
      onClick={handleCardClick}
      className={cn(
        "group flex cursor-pointer flex-col overflow-hidden transition-all hover:shadow-sm",
        quickSelectActive && "select-none",
        selected
          ? "border-primary ring-1 ring-primary/35"
          : quickSelectActive
            ? "border-border/80 hover:border-primary/60"
            : "border-border/80 hover:border-foreground/30"
      )}
    >
      {/* Optional Media / Link Preview Thumbnail */}
      {mediaSrc && (
        <div className="relative aspect-[16/9] w-full overflow-hidden border-b border-border/75 bg-muted/40">
          {firstMedia?.mediaType === "VIDEO" ? (
            <video
              src={mediaSrc}
              muted
              className="h-full w-full object-cover"
            />
          ) : (
            <img
              src={mediaSrc}
              alt={displayTitle}
              className="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
            />
          )}
          {item.media.length > 1 && (
            <Badge
              variant="secondary"
              className="absolute bottom-2 right-2 bg-background/85 px-1.5 py-0 font-mono text-[10px] backdrop-blur-sm"
            >
              +{item.media.length - 1}
            </Badge>
          )}
        </div>
      )}

      <CardContent className="flex flex-1 flex-col gap-2.5 p-3.5">
        {/* Top Row: Selection + Badges + Pin/Fav */}
        <div className="flex items-center justify-between gap-1.5">
          <div className="flex min-w-0 flex-wrap items-center gap-1">
            <button
              type="button"
              onClick={(e) => {
                e.stopPropagation();
                onToggleSelect(item.id, e);
              }}
              aria-label={selected ? "取消选择条目" : "选择条目"}
              data-testid={`knowledge-select-${item.id}`}
              className="mr-0.5 text-muted-foreground hover:text-foreground"
            >
              {selected ? (
                <CheckSquare className="h-3.5 w-3.5 text-primary" />
              ) : (
                <Square
                  className={cn(
                    "h-3.5 w-3.5",
                    quickSelectActive && "text-primary/75"
                  )}
                />
              )}
            </button>
            <Badge
              variant={item.status === "inbox" ? "warning" : "secondary"}
              className="px-1.5 py-0 text-[10px]"
            >
              {KNOWLEDGE_STATUS_LABELS[item.status]}
            </Badge>
            <Badge variant="outline" className="px-1.5 py-0 text-[10px]">
              {getKindIcon(item.kind)}
              {KNOWLEDGE_KIND_LABELS[item.kind]}
            </Badge>
          </div>

          <div
            className="flex shrink-0 items-center gap-0.5"
            onClick={(e) => e.stopPropagation()}
          >
            <button
              type="button"
              onClick={() => onTogglePin(item)}
              aria-label={item.pinned ? "取消置顶" : "置顶"}
              className="rounded p-1 text-muted-foreground hover:bg-secondary hover:text-foreground"
            >
              <Pin
                className={cn(
                  "h-3.5 w-3.5",
                  item.pinned && "fill-amber-500 text-amber-500"
                )}
              />
            </button>
            <button
              type="button"
              onClick={() => onToggleFavorite(item)}
              aria-label={item.favorite ? "取消收藏" : "收藏"}
              className="rounded p-1 text-muted-foreground hover:bg-secondary hover:text-foreground"
            >
              <Star
                className={cn(
                  "h-3.5 w-3.5",
                  item.favorite && "fill-amber-400 text-amber-500"
                )}
              />
            </button>
          </div>
        </div>

        {/* Title & Excerpt */}
        <div className="space-y-1">
          <h3 className="line-clamp-2 text-sm font-semibold leading-snug text-foreground">
            <HighlightedText text={displayTitle} query={searchQuery} />
          </h3>
          {displayExcerpt && (
            <p className="line-clamp-3 text-xs leading-relaxed text-muted-foreground">
              <HighlightedText text={displayExcerpt} query={searchQuery} />
            </p>
          )}
        </div>

        {/* Source URL Pill */}
        {item.sourceUrl && (
          <div
            className="flex items-center justify-between gap-1 rounded-md bg-secondary/45 px-2 py-1 text-[11px] text-muted-foreground"
            onClick={(e) => e.stopPropagation()}
          >
            <span className="flex min-w-0 items-center gap-1 truncate font-mono">
              <Link2 className="h-3 w-3 shrink-0" />
              <span className="truncate">
                {item.linkMetadata?.siteName || extractHostname(item.sourceUrl)}
              </span>
            </span>
            {onOpenExternalUrl && (
              <button
                type="button"
                onClick={() => onOpenExternalUrl(item.sourceUrl!)}
                aria-label="在浏览器打开链接"
                className="shrink-0 rounded p-0.5 hover:bg-secondary hover:text-foreground"
              >
                <ExternalLink className="h-3 w-3" />
              </button>
            )}
          </div>
        )}

        {/* Category & Tags */}
        <div className="mt-auto flex flex-wrap items-center gap-1 pt-1">
          {item.categoryName && (
            <Badge variant="secondary" className="px-2 py-0 text-[10px]">
              {category?.color && (
                <span
                  className="h-1.5 w-1.5 rounded-full"
                  style={{ backgroundColor: category.color }}
                />
              )}
              {item.categoryName}
            </Badge>
          )}
          {item.tags.slice(0, 4).map((tag) => (
            <Badge
              key={tag.id}
              variant="outline"
              className="px-1.5 py-0 text-[10px] font-normal text-muted-foreground"
            >
              #<HighlightedText text={tag.name} query={searchQuery} />
            </Badge>
          ))}
        </div>

        {/* Footer Actions */}
        <div
          className="flex items-center justify-between border-t border-border/70 pt-2 text-[11px]"
          onClick={(e) => e.stopPropagation()}
        >
          <span className="text-muted-foreground">
            {formatRelativeTime(item.updatedAt)}
          </span>
          <div className="flex items-center gap-1">
            {item.hasUndoSnapshot && (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                onClick={() => onUndoOrganize(item)}
                data-testid={`knowledge-undo-btn-${item.id}`}
                className="h-6 gap-1 px-2 text-[11px] text-amber-700 hover:text-amber-800 dark:text-amber-300"
              >
                <Undo2 className="h-3 w-3" />
                撤销整理
              </Button>
            )}
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={organizing}
              onClick={() => onOrganize(item)}
              data-testid={`knowledge-organize-btn-${item.id}`}
              className="h-6 gap-1 px-2 text-[11px]"
            >
              {organizing ? (
                <Loader2 className="h-3 w-3 animate-spin" />
              ) : isClipboardMode ? (
                <ClipboardList className="h-3 w-3" />
              ) : (
                <Sparkles className="h-3 w-3" />
              )}
              {isClipboardMode ? "剪贴板整理" : "一键整理"}
            </Button>
          </div>
        </div>
      </CardContent>
    </Card>
  );
}
