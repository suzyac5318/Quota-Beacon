import { describe, expect, it } from "vitest";
import { createExpandProgressFilter, EXPAND_COMMIT_LAG_FRAMES, measureCardExpandProgress } from "./widgetClipSync";

describe("widget clip synchronization helpers", () => {
  it("maps card geometry to normalized expansion progress using the smaller axis", () => {
    expect(measureCardExpandProgress(80, 80, 320, 320)).toBe(0);
    expect(measureCardExpandProgress(200, 200, 320, 320)).toBe(0.5);
    expect(measureCardExpandProgress(320, 320, 320, 320)).toBe(1);
    expect(measureCardExpandProgress(320, 200, 320, 320)).toBe(0.5);
    expect(measureCardExpandProgress(291, 291, 291, 291)).toBe(1);
    expect(measureCardExpandProgress(185.5, 185.5, 291, 291)).toBeCloseTo(0.5, 5);
    expect(measureCardExpandProgress(80, 80, 100, 100)).toBeNull();
    expect(measureCardExpandProgress(0, 0, 320, 320)).toBeNull();
  });

  it("holds back expansion output for commit lag frames and never exceeds measured size", () => {
    expect(EXPAND_COMMIT_LAG_FRAMES).toBe(2);
    const filter = createExpandProgressFilter(2);

    expect(filter.push(0.2)).toBeNull();
    expect(filter.push(0.45)).toBeNull();
    expect(filter.push(0.7)).toBe(0.2);
    expect(filter.push(0.35)).toBe(0.35);
    expect(filter.push(0.9)).toBe(0.7);
    expect(filter.isSettled()).toBe(false);

    expect(filter.push(1)).toBe(0.35);
    expect(filter.push(1)).toBe(0.9);
    expect(filter.isSettled()).toBe(false);
    expect(filter.push(1)).toBe(1);
    expect(filter.isSettled()).toBe(true);
  });
});
