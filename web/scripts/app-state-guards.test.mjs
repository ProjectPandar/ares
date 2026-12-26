import { describe, expect, mock, test } from "bun:test";

function createFakeStore(initial) {
  let state = { ...initial };
  const listeners = new Set();
  return {
    getState: () => state,
    setState(patch) {
      const prev = state;
      const next = typeof patch === "function" ? patch(state) : patch;
      state = { ...state, ...next };
      for (const listener of listeners) listener(state, prev);
    },
    subscribe(listener) {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    reset(next) {
      state = { ...next };
    },
  };
}

/**
 * Failure inventory for `openStlSession` supersession and WASM handle cleanup:
 * 1. Rapidly switching presets A -> B on the same STL file lets slower opening A resolve after B
 *    and overwrite `useApp.plater` with stale `platerA` while freeing live `platerB`.
 * 2. A throw in `setInstalledVendors`, `inheritPurgeMode`, or `scene()` after
 *    `createPlaterSession*WithProfiles` allocates a `PlaterSession` leaks the WASM handle.
 */
describe("stlSession supersession race and handle cleanup", () => {
  test("superseded preset-switch opening frees stale session without clobbering newer session, and errors free handle", async () => {
    const store = createFakeStore({
      file: null,
      plater: null,
      scene: null,
      currentPlate: 0,
      arrange: null,
      openingStlSession: false,
      slice: { status: "idle" },
    });

    const created = [];
    let nextBehavior = null;
    const fakeSlicer = {
      async createPlaterSessionWithProfiles(_bytes, _name, _cat, selection) {
        const behavior = nextBehavior?.(selection) ?? {};
        const handle = {
          printer: selection.machine,
          freed: 0,
          async setInstalledVendors() {
            if (behavior.failVendors) throw new Error("vendors failed");
          },
          async inheritPurgeMode() {},
          async scene() {
            if (behavior.sceneGate) await behavior.sceneGate;
            if (behavior.failScene) throw new Error("scene failed");
            return { format: "stl", objects: [{ id: 1, name: selection.machine }], plates: [] };
          },
          free() {
            this.freed++;
          },
        };
        created.push(handle);
        return handle;
      },
    };

    mock.module("../app/src/state/store.ts", () => ({
      useApp: store,
      invalidatedSlices: () => ({ plateSlices: {}, plateErrors: {}, slice: { status: "idle" } }),
    }));
    mock.module("../app/src/state/slicer.ts", () => ({ slicer: fakeSlicer }));
    mock.module("../app/src/state/presetCatalog.ts", () => ({ presetCatalog: async () => ({}) }));
    mock.module("../app/src/state/presetSlice.ts", () => ({
      profileRequest: async (_scene, selection) => ({
        selection: { machine: selection.printer, process: selection.process, filaments: selection.filaments },
        options: { seed: 0, placement: "center" },
      }),
    }));
    mock.module("../app/src/state/arrange.ts", () => ({ loadArrangeSettings: async () => undefined }));
    mock.module("../app/src/state/nozzleCount.ts", () => ({ keepNozzleCount: async () => undefined }));

    const { openStlSession } = await import("../app/src/state/stlSession.ts");

    const file = { kind: "single", name: "cube.stl", bytes: new Uint8Array([1, 2, 3]) };
    const scene = { format: "stl", objects: [], plates: [] };
    const sources = { vendors: ["BBL"], presetImports: [] };
    store.reset({ file, plater: null, scene, currentPlate: 0, arrange: null, slice: { status: "idle" } });

    // 1. Out-of-order preset switch: A starts first and blocks on scene(), B finishes first, then A settles.
    let releaseA;
    const gateA = new Promise((resolve) => {
      releaseA = resolve;
    });
    nextBehavior = (sel) => (sel.machine === "Printer A" ? { sceneGate: gateA } : {});

    const openA = openStlSession(file, scene, { printer: "Printer A", process: "P1", filaments: ["PLA"] }, sources);
    await new Promise((resolve) => setTimeout(resolve, 10));
    const openB = openStlSession(file, scene, { printer: "Printer B", process: "P2", filaments: ["PLA"] }, sources);
    await openB;

    const platerA = created.find((h) => h.printer === "Printer A");
    const platerB = created.find((h) => h.printer === "Printer B");
    expect(store.getState().plater).toBe(platerB);

    releaseA();
    await openA;

    expect(store.getState().plater).toBe(platerB);
    expect(platerB.freed).toBe(0);
    expect(platerA.freed).toBe(1);

    // 2. Error after createPlaterSessionWithProfiles must free the newly allocated handle.
    nextBehavior = () => ({ failScene: true });
    await expect(
      openStlSession(file, scene, { printer: "Printer C", process: "P3", filaments: ["PLA"] }, sources),
    ).rejects.toThrow("scene failed");
    const platerC = created.find((h) => h.printer === "Printer C");
    expect(platerC.freed).toBe(1);
    expect(store.getState().plater).toBe(platerB);
    expect(platerB.freed).toBe(0);
  });
});
