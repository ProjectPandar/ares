import { describe, expect, mock, test } from "bun:test";

/**
 * Failure inventory for import supersession guards and WASM handle cleanup:
 * 1. A late session import must not overwrite a newer one: `beginSessionImport` returns a
 *    generation predicate that turns false after the next import or `cancelSessionImports`.
 * 2. `handOffPreviousSession` always frees the replaced `PlaterSession`, including when
 *    `keepNozzleCount` throws while transferring nozzle stats.
 */
describe("session import supersession guards and handle cleanup", () => {
  test("a newer import invalidates the older predicate and handoff frees the replaced session", async () => {
    let failKeepNozzle = false;
    const keepCalls = [];
    mock.module("../app/src/state/nozzleCount.ts", () => ({
      keepNozzleCount: async (plater, previous) => {
        keepCalls.push([plater, previous]);
        if (failKeepNozzle) throw new Error("nozzle handoff failed");
      },
      seedNozzleCount: async () => undefined,
    }));
    mock.module("../app/src/state/store.ts", () => ({
      useApp: { getState: () => ({}), setState: () => undefined },
      invalidatedSlices: () => ({ plateSlices: {}, plateErrors: {}, slice: { status: "idle" } }),
    }));
    const { beginSessionImport, cancelSessionImports, handOffPreviousSession } =
      await import("../app/src/state/importSession.ts");

    const first = beginSessionImport();
    expect(first()).toBe(true);
    const second = beginSessionImport();
    expect(first()).toBe(false);
    expect(second()).toBe(true);
    cancelSessionImports();
    expect(second()).toBe(false);

    const makePlater = (tag) => ({
      tag,
      freed: 0,
      free() {
        this.freed++;
      },
    });
    const previousA = makePlater("A");
    const current = makePlater("B");
    await handOffPreviousSession(current, previousA, false);
    expect(previousA.freed).toBe(1);
    expect(current.freed).toBe(0);
    expect(keepCalls).toEqual([]);

    failKeepNozzle = true;
    const previousC = makePlater("C");
    await expect(handOffPreviousSession(current, previousC, true)).rejects.toThrow("nozzle handoff failed");
    expect(previousC.freed).toBe(1);
    expect(current.freed).toBe(0);
  });
});
