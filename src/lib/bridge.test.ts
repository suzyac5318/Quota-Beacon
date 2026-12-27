import { describe, expect, it } from "vitest";
import { isPlausibleWidgetCssScale, normalizeRefreshRequestMode } from "./bridge";

describe("desktop refresh events", () => {
  it("preserves forced account relogin refreshes", () => {
    expect(normalizeRefreshRequestMode("account-relogin")).toBe("account-relogin");
    expect(normalizeRefreshRequestMode("manual")).toBe("manual");
    expect(normalizeRefreshRequestMode("unexpected")).toBe("auto");
  });
});

describe("widget css scale plausibility", () => {
  it("rejects transient resize mismatch scales while allowing fractional DPI", () => {
    expect(isPlausibleWidgetCssScale(1.6, 1.5)).toBe(true);
    expect(isPlausibleWidgetCssScale(1.75, 1.6)).toBe(true);
    expect(isPlausibleWidgetCssScale(3.2, 1.0)).toBe(false);
    expect(isPlausibleWidgetCssScale(4.8, 1.5)).toBe(false);
    expect(isPlausibleWidgetCssScale(0.3125, 1.0)).toBe(false);
    expect(isPlausibleWidgetCssScale(Number.NaN, 1.5)).toBe(false);
  });
});
