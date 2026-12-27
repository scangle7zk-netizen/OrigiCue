import { describe, expect, it } from "vitest";
import {
  extractVariables,
  parseTemplateSegments,
  renderTemplate,
  syncVariableFormValues,
} from "@/lib/variables";

describe("variables template utilities", () => {
  it("extracts unique {{variable}} names in first-seen order across multiple texts", () => {
    const vars = extractVariables(
      "Portrait of {{主体人物}} at {{ 场景地点 }} with {{主体人物}} details",
      "使用 {{镜头焦段}} 镜头拍摄 {{ 场景地点 }} 的 {{光线氛围}}",
      null,
      undefined,
      ""
    );

    expect(vars).toEqual(["主体人物", "场景地点", "镜头焦段", "光线氛围"]);
  });

  it("handles edge cases with empty braces, unclosed braces, and special names", () => {
    const vars = extractVariables(
      "Ignore {{}} and {{   }} and {single} and {{unclosed, keep {{style_v2}} and {{camera-lens}}"
    );

    expect(vars).toEqual(["style_v2", "camera-lens"]);
  });

  it("renders filled variables and preserves placeholders for unfilled or empty values", () => {
    const tpl =
      "A {{style}} photo of {{subject}} in {{location}}, repeating {{subject}} with {{lighting}}.";

    const rendered = renderTemplate(tpl, {
      style: "cinematic 35mm",
      subject: "a lone traveler",
      location: "",
      lighting: undefined,
    });

    expect(rendered).toBe(
      "A cinematic 35mm photo of a lone traveler in {{location}}, repeating a lone traveler with {{lighting}}."
    );
  });

  it("returns empty string for empty template", () => {
    expect(renderTemplate("", { a: "1" })).toBe("");
  });

  it("splits template into ordered text and variable segments", () => {
    const segments = parseTemplateSegments(
      "Prefix {{ 主体 }} middle {{光线}} suffix"
    );

    expect(segments).toEqual([
      { type: "text", raw: "Prefix " },
      { type: "variable", raw: "{{ 主体 }}", variableName: "主体" },
      { type: "text", raw: " middle " },
      { type: "variable", raw: "{{光线}}", variableName: "光线" },
      { type: "text", raw: " suffix" },
    ]);
    expect(parseTemplateSegments("")).toEqual([]);
  });

  it("syncs variable form values while preserving existing entries and dropping removed ones", () => {
    const synced = syncVariableFormValues(["主体", "光线", "镜头"], {
      主体: "红衣少女",
      旧变量: "应被移除",
    });

    expect(synced).toEqual({
      主体: "红衣少女",
      光线: "",
      镜头: "",
    });
  });
});
