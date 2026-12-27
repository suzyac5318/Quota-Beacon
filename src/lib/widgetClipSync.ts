export const COMPACT_CARD_SIZE = 80;
export const EXPAND_COMMIT_LAG_FRAMES = 2;

export function measureCardExpandProgress(
  cardWidth: number,
  cardHeight: number,
  viewportWidth: number,
  viewportHeight: number,
): number | null {
  const spanW = viewportWidth - COMPACT_CARD_SIZE;
  const spanH = viewportHeight - COMPACT_CARD_SIZE;
  if (
    !Number.isFinite(cardWidth)
    || !Number.isFinite(cardHeight)
    || !Number.isFinite(viewportWidth)
    || !Number.isFinite(viewportHeight)
    || spanW <= 40
    || spanH <= 40
    || cardWidth <= 0
    || cardHeight <= 0
  ) {
    return null;
  }
  const progressW = (cardWidth - COMPACT_CARD_SIZE) / spanW;
  const progressH = (cardHeight - COMPACT_CARD_SIZE) / spanH;
  return Math.max(0, Math.min(1, Math.min(progressW, progressH)));
}

export function createExpandProgressFilter(lagFrames = EXPAND_COMMIT_LAG_FRAMES) {
  const queue: number[] = [];
  let lastOutput: number | null = null;
  let settled = false;

  return {
    push(measured: number): number | null {
      const clamped = Math.max(0, Math.min(1, measured));
      queue.push(clamped);
      if (queue.length <= lagFrames) {
        return null;
      }
      const buffered = queue.shift()!;
      const candidate = Math.min(buffered, clamped);
      if (clamped >= 0.998 && candidate >= 0.998) {
        settled = true;
        lastOutput = 1;
        return 1;
      }
      lastOutput = candidate;
      return candidate;
    },
    isSettled(): boolean {
      return settled;
    },
    getLastOutput(): number | null {
      return lastOutput;
    },
  };
}
