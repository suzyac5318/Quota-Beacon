import { expect, it, vi } from "vitest";
import { createRefresh } from "./refresh";

it("shares concurrent hover and timer refreshes and allows retry after failure", async () => {
  const gate = createRefresh<number>();
  const load = vi.fn().mockRejectedValueOnce(new Error()).mockResolvedValue(42);
  const apply = vi.fn(), fail = vi.fn();
  await Promise.all([gate.run(load, apply, fail), gate.run(load, apply, fail)]);
  expect(load).toHaveBeenCalledTimes(1);
  expect(fail).toHaveBeenCalledTimes(1);
  await gate.run(load, apply, fail);
  expect(apply).toHaveBeenCalledWith(42);
});

it.each([true, false])("ignores a late account response (success=%s)", async (ok) => {
  const gate = createRefresh<number>();
  const apply = vi.fn(), fail = vi.fn();
  let finish!: () => void;
  const old = gate.run(() => new Promise((resolve, reject) => {
    finish = () => ok ? resolve(12) : reject(new Error());
  }), apply, fail);
  await Promise.resolve();
  gate.invalidate();
  await gate.run(async () => 99, apply, fail);
  finish();
  await old;
  expect(apply.mock.calls).toEqual([[99]]);
  expect(fail).not.toHaveBeenCalled();
});
