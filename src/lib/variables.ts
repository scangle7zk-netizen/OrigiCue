/**
 * Template variable extraction & substitution utilities for `{{变量名}}` placeholders.
 */

const VARIABLE_REGEX = /\{\{\s*([^{}\s][^{}]*?)\s*\}\}/g;
const SEGMENT_SPLIT_REGEX = /(\{\{\s*[^{}\s][^{}]*?\s*\}\})/g;
const SINGLE_VARIABLE_REGEX = /^\{\{\s*([^{}\s][^{}]*?)\s*\}\}$/;

export interface TemplateSegment {
  type: "text" | "variable";
  raw: string;
  variableName?: string;
}

/**
 * Extracts unique `{{variable}}` names from one or more template strings while preserving first-seen order.
 */
export function extractVariables(...texts: Array<string | null | undefined>): string[] {
  const seen = new Set<string>();
  const ordered: string[] = [];

  for (const text of texts) {
    if (!text) continue;
    VARIABLE_REGEX.lastIndex = 0;
    let match: RegExpExecArray | null = VARIABLE_REGEX.exec(text);
    while (match !== null) {
      const name = match[1]?.trim();
      if (name && !seen.has(name)) {
        seen.add(name);
        ordered.push(name);
      }
      match = VARIABLE_REGEX.exec(text);
    }
  }

  return ordered;
}

/**
 * Replaces `{{variable}}` tokens using `values`. Unfilled/empty variables retain their original placeholder.
 */
export function renderTemplate(
  template: string,
  values: Record<string, string | undefined>
): string {
  if (!template) return "";
  return template.replace(VARIABLE_REGEX, (fullMatch, rawName: string) => {
    const key = rawName.trim();
    const replacement = values[key];
    if (replacement === undefined || replacement === "") {
      return fullMatch;
    }
    return replacement;
  });
}

/**
 * Splits a template into text and variable segments for highlighted preview rendering.
 */
export function parseTemplateSegments(template: string): TemplateSegment[] {
  if (!template) return [];
  const parts = template.split(SEGMENT_SPLIT_REGEX);
  const segments: TemplateSegment[] = [];

  for (const part of parts) {
    if (!part) continue;
    const match = SINGLE_VARIABLE_REGEX.exec(part);
    if (match && match[1]) {
      segments.push({
        type: "variable",
        raw: part,
        variableName: match[1].trim(),
      });
    } else {
      segments.push({
        type: "text",
        raw: part,
      });
    }
  }

  return segments;
}

/**
 * Creates a default empty form value map for a list of variables while preserving existing entries.
 */
export function syncVariableFormValues(
  variables: string[],
  existing: Record<string, string>
): Record<string, string> {
  const next: Record<string, string> = {};
  for (const name of variables) {
    next[name] = existing[name] ?? "";
  }
  return next;
}
