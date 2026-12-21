// Share a pending request until the account changes. A late response from
// the previous account must never update the current account's display.
export function createRefresh<T>() {
  let pending: Promise<void> | undefined;
  return {
    invalidate() { pending = undefined; },
    run(load: () => Promise<T>, apply: (value: T) => void, fail: () => void) {
      if (pending) return pending;
      const task: Promise<void> = Promise.resolve().then(load).then(
        value => { if (pending === task) apply(value); },
        () => { if (pending === task) fail(); },
      ).finally(() => {
        if (pending === task) pending = undefined;
      });
      pending = task;
      return task;
    },
  };
}
