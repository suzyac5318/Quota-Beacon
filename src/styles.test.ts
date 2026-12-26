// @vitest-environment jsdom

// @ts-expect-error Vitest runs in Node; the production bundle does not include this test module.
import { readFileSync } from "node:fs";
import { createElement } from "react";
import { render } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { PalettePreview } from "./components/PalettePreview";

vi.mock("./lib/bridge", () => ({
  closePalettePreview: vi.fn(async () => {}),
  listenPaletteController: vi.fn(async () => () => {}),
  updatePalettePreview: vi.fn(async () => {}),
}));

describe("palette preview typography", () => {
  it("keeps the compact description styles away from the animated percentage", () => {
    const view = render(createElement(PalettePreview));
    const description = view.getByText("拖动查看 0%–100% 的背景效果");
    const animatedValue = view.container.querySelector("output span");

    expect(description.classList.contains("palette-preview__description")).toBe(true);
    expect(animatedValue?.classList.contains("palette-preview__description")).toBe(false);
  });
});

describe("antigravity metric row alignment", () => {
  it("aligns Gemini 5h and Claude 5h to top-left without crossing the progress bar start", () => {
    const css = readFileSync("src/styles.css", "utf8");
    const rule = (selector: string) => {
      const escaped = selector.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      const match = css.match(new RegExp(`^${escaped}\\s*\\{([^}]*)\\}`, "m"));
      return match?.[1] ?? "";
    };

    const metricRow = rule(".quota-card--antigravity .metric-row");
    expect(metricRow).toContain("grid-template-columns: max-content minmax(0, 1fr) 74px");
    expect(metricRow).toContain("align-items: start");

    const blocks = rule(".pool-primary-block, .pool-claude-short");
    expect(blocks).toContain("gap: 10px");
    expect(blocks).toContain("justify-content: flex-start");
    expect(blocks).toContain("align-items: center");
    expect(blocks).toContain("width: fit-content");
    expect(rule(".pool-primary-block")).toContain("justify-self: start");
    expect(rule(".pool-claude-short")).toContain("justify-self: center");

    const primaryMetric = rule(".quota-card--antigravity .primary-metric");
    expect(primaryMetric).toContain("margin: 0");
    expect(primaryMetric).not.toMatch(/margin-left:\s*-/);

    const primarySpan = rule(".quota-card--antigravity .primary-metric span");
    expect(primarySpan).toContain("font-size: 54px");
    expect(primarySpan).toContain("letter-spacing: -.06em");
    expect(primarySpan).toContain("font-variant-numeric: proportional-nums");

    const claudeStrong = rule(".pool-claude-short strong");
    expect(claudeStrong).toContain("font-size: 54px");
    expect(claudeStrong).toContain("letter-spacing: -.06em");
    expect(claudeStrong).toContain("font-variant-numeric: proportional-nums");

    const primarySmall = rule(".quota-card--antigravity .primary-metric small");
    expect(primarySmall).toContain("margin-left: 1px");
    expect(primarySmall).toContain("font-size: 17px");

    const claudeSmall = rule(".pool-claude-short strong small");
    expect(claudeSmall).toContain("margin-left: 1px");
    expect(claudeSmall).toContain("font-size: 17px");
  });
});
