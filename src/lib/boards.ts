import dagre from "@dagrejs/dagre";
import type {
  BoardFieldDef,
  BoardFieldType,
  BoardFieldValue,
  BoardItem,
  BoardMapDirection,
  BoardMapEdge,
  BoardMapNode,
  BoardMapNodeLayoutPatch,
  BoardSelectOption,
} from "@/types";

export const BOARD_COLOR_PALETTE = [
  "#6366f1",
  "#0ea5e9",
  "#10b981",
  "#f59e0b",
  "#ec4899",
  "#8b5cf6",
  "#ef4444",
  "#14b8a6",
  "#64748b",
] as const;

export const BOARD_ICON_OPTIONS = [
  { value: "film", label: "电影" },
  { value: "tv", label: "追番" },
  { value: "book", label: "阅读" },
  { value: "gamepad", label: "游戏" },
  { value: "layout", label: "通用" },
  { value: "sparkles", label: "灵感" },
  { value: "music", label: "音乐" },
  { value: "compass", label: "旅行" },
] as const;

export const GROUP_NOTE_COLORS = [
  { value: "#6366f1", label: "靛蓝" },
  { value: "#0ea5e9", label: "晴蓝" },
  { value: "#10b981", label: "翡翠" },
  { value: "#f59e0b", label: "琥珀" },
  { value: "#ec4899", label: "玫红" },
  { value: "#8b5cf6", label: "紫罗兰" },
  { value: "#64748b", label: "石板灰" },
] as const;

export const DEFAULT_ITEM_NODE_WIDTH = 228;
export const DEFAULT_ITEM_NODE_HEIGHT = 132;
export const DEFAULT_NOTE_NODE_WIDTH = 200;
export const DEFAULT_NOTE_NODE_HEIGHT = 110;
export const DEFAULT_GROUP_NODE_WIDTH = 340;
export const DEFAULT_GROUP_NODE_HEIGHT = 220;

export function getPrimaryStatusField(
  fields: BoardFieldDef[]
): BoardFieldDef | null {
  return (
    fields.find((f) => f.fieldType === "select" && f.isPrimaryStatus) ??
    fields.find((f) => f.fieldType === "select") ??
    null
  );
}

export function getPrimaryCounterField(
  fields: BoardFieldDef[]
): BoardFieldDef | null {
  return (
    fields.find((f) => f.fieldType === "counter" && f.isPrimaryCounter) ??
    fields.find((f) => f.fieldType === "counter") ??
    null
  );
}

export function getCardVisibleFields(fields: BoardFieldDef[]): BoardFieldDef[] {
  return [...fields]
    .filter((f) => f.showOnCard)
    .sort((a, b) => a.sortOrder - b.sortOrder);
}

export function getSelectOptionMeta(
  field: BoardFieldDef | null | undefined,
  rawValue: BoardFieldValue | undefined
): BoardSelectOption | null {
  if (!field || typeof rawValue !== "string") return null;
  return field.options.find((opt) => opt.value === rawValue) ?? null;
}

const COMPLETED_STATUS_KEYWORDS = [
  "已看",
  "看完",
  "已读",
  "读完",
  "通关",
  "完成",
  "白金",
  "done",
  "completed",
  "watched",
  "finished",
  "read",
];

export function isCompletedStatusOption(option: BoardSelectOption): boolean {
  const combined = `${option.value} ${option.label}`.toLowerCase();
  return COMPLETED_STATUS_KEYWORDS.some((kw) => combined.includes(kw));
}

export interface ComputedBoardStats {
  totalItems: number;
  primaryStatusField: BoardFieldDef | null;
  statusCounts: Record<string, number>;
  completedLabel: string;
  completedCount: number;
  completionRate: number;
  primaryCounterField: BoardFieldDef | null;
  totalCounterValue: number;
}

export function computeBoardStats(
  fields: BoardFieldDef[],
  items: BoardItem[]
): ComputedBoardStats {
  const primaryStatusField = getPrimaryStatusField(fields);
  const primaryCounterField = getPrimaryCounterField(fields);
  const statusCounts: Record<string, number> = {};

  if (primaryStatusField) {
    for (const opt of primaryStatusField.options) {
      statusCounts[opt.value] = 0;
    }
  }

  let totalCounterValue = 0;

  for (const item of items) {
    if (primaryStatusField) {
      const val = item.fieldValues[primaryStatusField.id];
      if (typeof val === "string" && val.length > 0) {
        statusCounts[val] = (statusCounts[val] ?? 0) + 1;
      }
    }
    if (primaryCounterField) {
      const rawCount = item.fieldValues[primaryCounterField.id];
      if (typeof rawCount === "number" && Number.isFinite(rawCount)) {
        totalCounterValue += Math.max(0, rawCount);
      }
    }
  }

  let completedCount = 0;
  let completedLabel = "已完成";

  if (primaryStatusField && primaryStatusField.options.length > 0) {
    const completedOpts = primaryStatusField.options.filter(
      isCompletedStatusOption
    );
    const targetOpts =
      completedOpts.length > 0
        ? completedOpts
        : [primaryStatusField.options[primaryStatusField.options.length - 1]!];

    completedLabel = targetOpts[0]?.label ?? "已完成";
    for (const opt of targetOpts) {
      completedCount += statusCounts[opt.value] ?? 0;
    }
  }

  const totalItems = items.length;
  const completionRate =
    totalItems > 0 ? Math.round((completedCount / totalItems) * 100) : 0;

  return {
    totalItems,
    primaryStatusField,
    statusCounts,
    completedLabel,
    completedCount,
    completionRate,
    primaryCounterField,
    totalCounterValue,
  };
}

export function formatFieldValuePreview(
  field: BoardFieldDef,
  value: BoardFieldValue | undefined
): string {
  if (value === null || value === undefined) return "";
  if (field.fieldType === "select") {
    const opt = getSelectOptionMeta(field, value);
    return opt?.label ?? String(value);
  }
  if (field.fieldType === "counter") {
    const num = typeof value === "number" ? value : Number(value) || 0;
    return `${num}${field.counterUnit ? ` ${field.counterUnit}` : ""}`;
  }
  if (field.fieldType === "rating") {
    const num = typeof value === "number" ? value : Number(value) || 0;
    if (num <= 0) return "";
    return `${num} / ${field.ratingMax ?? 5}`;
  }
  if (field.fieldType === "multiselect") {
    return Array.isArray(value) ? value.join(" · ") : String(value);
  }
  return String(value);
}

export function createEmptyFieldDef(
  fieldType: BoardFieldType,
  sortOrder: number
): BoardFieldDef {
  const id = `fld_${Date.now().toString(36)}_${Math.random()
    .toString(36)
    .slice(2, 6)}`;
  const defaults: Record<BoardFieldType, Partial<BoardFieldDef>> = {
    select: {
      name: "状态",
      options: [
        { value: "todo", label: "待开始", color: "#64748b" },
        { value: "doing", label: "进行中", color: "#0ea5e9" },
        { value: "done", label: "已完成", color: "#10b981" },
      ],
    },
    counter: {
      name: "次数",
      counterUnit: "次",
      counterMax: null,
    },
    rating: {
      name: "评分",
      ratingMax: 5,
    },
    multiselect: {
      name: "分类标签",
    },
    date: {
      name: "日期",
    },
    text: {
      name: "短文本",
    },
    textarea: {
      name: "备注",
    },
    url: {
      name: "相关链接",
    },
  };

  return {
    id,
    name: defaults[fieldType].name ?? "自定义字段",
    fieldType,
    options: defaults[fieldType].options ?? [],
    isPrimaryStatus: false,
    isPrimaryCounter: false,
    counterUnit: defaults[fieldType].counterUnit ?? null,
    counterMax: defaults[fieldType].counterMax ?? null,
    ratingMax: defaults[fieldType].ratingMax ?? null,
    placeholder: null,
    showOnCard: fieldType !== "textarea",
    sortOrder,
  };
}

function getNodeDimensions(node: BoardMapNode): { width: number; height: number } {
  if (node.nodeType === "group") {
    return {
      width: node.width ?? DEFAULT_GROUP_NODE_WIDTH,
      height: node.height ?? DEFAULT_GROUP_NODE_HEIGHT,
    };
  }
  if (node.nodeType === "note") {
    return {
      width: node.width ?? DEFAULT_NOTE_NODE_WIDTH,
      height: node.height ?? DEFAULT_NOTE_NODE_HEIGHT,
    };
  }
  return {
    width: node.width ?? DEFAULT_ITEM_NODE_WIDTH,
    height: node.height ?? DEFAULT_ITEM_NODE_HEIGHT,
  };
}

/**
 * Group-aware Dagre auto-layout engine for series maps (`LR` horizontal timeline or `TB` vertical tree).
 * Lays out child nodes inside each group first so the group container accurately wraps all children,
 * then lays out top-level groups and ungrouped nodes cleanly without overlap.
 */
export function computeAutoLayoutForMap(
  nodes: BoardMapNode[],
  edges: BoardMapEdge[],
  direction: BoardMapDirection
): BoardMapNodeLayoutPatch[] {
  if (nodes.length === 0) return [];

  const nodeById = new Map<string, BoardMapNode>();
  for (const node of nodes) {
    nodeById.set(node.id, node);
  }

  const groupNodes = nodes.filter((n) => n.nodeType === "group");
  const groupIdSet = new Set(groupNodes.map((g) => g.id));

  // Partition children per valid group
  const childrenByGroup = new Map<string, BoardMapNode[]>();
  for (const g of groupNodes) {
    childrenByGroup.set(g.id, []);
  }

  const topLevelNonGroups: BoardMapNode[] = [];
  for (const node of nodes) {
    if (node.nodeType === "group") continue;
    if (node.parentGroupId && groupIdSet.has(node.parentGroupId)) {
      childrenByGroup.get(node.parentGroupId)!.push(node);
    } else {
      topLevelNonGroups.push(node);
    }
  }

  const groupSizes = new Map<string, { width: number; height: number }>();
  const childPatches: BoardMapNodeLayoutPatch[] = [];

  const GROUP_PAD_TOP = 50;
  const GROUP_PAD_SIDE = 24;
  const GROUP_PAD_BOTTOM = 24;

  // Step 1: Layout children inside each group independently and compute wrapping container size
  for (const group of groupNodes) {
    const children = childrenByGroup.get(group.id) ?? [];
    if (children.length === 0) {
      groupSizes.set(group.id, {
        width: Math.max(group.width ?? DEFAULT_GROUP_NODE_WIDTH, 260),
        height: Math.max(group.height ?? DEFAULT_GROUP_NODE_HEIGHT, 160),
      });
      continue;
    }

    const childIds = new Set(children.map((c) => c.id));
    const subGraph = new dagre.graphlib.Graph();
    subGraph.setDefaultEdgeLabel(() => ({}));
    subGraph.setGraph({
      rankdir: direction,
      nodesep: 28,
      ranksep: 44,
      marginx: 0,
      marginy: 0,
    });

    for (const child of children) {
      const dims = getNodeDimensions(child);
      subGraph.setNode(child.id, { width: dims.width, height: dims.height });
    }

    for (const edge of edges) {
      if (childIds.has(edge.sourceNodeId) && childIds.has(edge.targetNodeId)) {
        subGraph.setEdge(edge.sourceNodeId, edge.targetNodeId);
      }
    }

    dagre.layout(subGraph);

    let minX = Number.POSITIVE_INFINITY;
    let minY = Number.POSITIVE_INFINITY;
    let maxX = Number.NEGATIVE_INFINITY;
    let maxY = Number.NEGATIVE_INFINITY;

    const rawPositions = new Map<
      string,
      { x: number; y: number; width: number; height: number }
    >();

    for (const child of children) {
      const placed = subGraph.node(child.id) as
        | { x: number; y: number; width: number; height: number }
        | undefined;
      const dims = getNodeDimensions(child);
      const cx = placed?.x ?? dims.width / 2;
      const cy = placed?.y ?? dims.height / 2;
      const left = cx - dims.width / 2;
      const top = cy - dims.height / 2;
      rawPositions.set(child.id, {
        x: left,
        y: top,
        width: dims.width,
        height: dims.height,
      });
      minX = Math.min(minX, left);
      minY = Math.min(minY, top);
      maxX = Math.max(maxX, left + dims.width);
      maxY = Math.max(maxY, top + dims.height);
    }

    const contentW = Math.max(0, maxX - minX);
    const contentH = Math.max(0, maxY - minY);

    groupSizes.set(group.id, {
      width: Math.max(280, Math.round(contentW + GROUP_PAD_SIDE * 2)),
      height: Math.max(170, Math.round(contentH + GROUP_PAD_TOP + GROUP_PAD_BOTTOM)),
    });

    for (const child of children) {
      const pos = rawPositions.get(child.id);
      if (!pos) continue;
      childPatches.push({
        nodeId: child.id,
        x: Math.round(pos.x - minX + GROUP_PAD_SIDE),
        y: Math.round(pos.y - minY + GROUP_PAD_TOP),
        width: child.width,
        height: child.height,
        parentGroupId: group.id,
        zIndex: Math.max(child.zIndex, 10),
      });
    }
  }

  // Step 2: Layout top-level groups and ungrouped nodes
  const topGraph = new dagre.graphlib.Graph();
  topGraph.setDefaultEdgeLabel(() => ({}));
  topGraph.setGraph({
    rankdir: direction,
    nodesep: 42,
    ranksep: 68,
    marginx: 24,
    marginy: 24,
  });

  const topNodes: BoardMapNode[] = [...groupNodes, ...topLevelNonGroups];
  const topIdSet = new Set(topNodes.map((n) => n.id));

  for (const node of topNodes) {
    const dims =
      node.nodeType === "group"
        ? (groupSizes.get(node.id) ?? getNodeDimensions(node))
        : getNodeDimensions(node);
    topGraph.setNode(node.id, { width: dims.width, height: dims.height });
  }

  const resolveTopId = (nodeId: string): string | null => {
    const node = nodeById.get(nodeId);
    if (!node) return null;
    if (node.parentGroupId && groupIdSet.has(node.parentGroupId)) {
      return node.parentGroupId;
    }
    return topIdSet.has(node.id) ? node.id : null;
  };

  const addedTopEdges = new Set<string>();
  for (const edge of edges) {
    const src = resolveTopId(edge.sourceNodeId);
    const dst = resolveTopId(edge.targetNodeId);
    if (!src || !dst || src === dst) continue;
    const key = `${src}->${dst}`;
    if (addedTopEdges.has(key)) continue;
    addedTopEdges.add(key);
    topGraph.setEdge(src, dst);
  }

  dagre.layout(topGraph);

  const topPatches: BoardMapNodeLayoutPatch[] = [];
  for (const node of topNodes) {
    const placed = topGraph.node(node.id) as
      | { x: number; y: number; width: number; height: number }
      | undefined;
    const dims =
      node.nodeType === "group"
        ? (groupSizes.get(node.id) ?? getNodeDimensions(node))
        : getNodeDimensions(node);
    const left = Math.round((placed?.x ?? dims.width / 2) - dims.width / 2);
    const top = Math.round((placed?.y ?? dims.height / 2) - dims.height / 2);

    topPatches.push({
      nodeId: node.id,
      x: left,
      y: top,
      width: node.nodeType === "group" ? dims.width : node.width,
      height: node.nodeType === "group" ? dims.height : node.height,
      parentGroupId: null,
      zIndex: node.nodeType === "group" ? 0 : Math.max(node.zIndex, 10),
    });
  }

  return [...topPatches, ...childPatches];
}
