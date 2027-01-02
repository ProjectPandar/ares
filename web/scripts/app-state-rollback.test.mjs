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
 * Failure inventory for undo snapshot rollback and stale-session overwrite guards:
 * 1. `arrange()` fails (e.g., locked plate) without calling `discardSnapshot()`, leaving a phantom
 *    undo entry, and applies layout onto a newly opened session if `plater` changed mid-flight.
 * 2. `autoOrient()` fails without calling `discardSnapshot()` and applies stale layout on session switch.
 * 3. `assembleSelection()` fails without calling `discardSnapshot()` and applies stale layout on session switch.
 * 4. `cutObjects()` / `pasteClipboard()` / `cloneObjects()` / `deleteSelection()` fail without
 *    calling `discardSnapshot()` and apply stale layouts on session switch.
 */
describe("app state snapshot rollback and stale-session guards", () => {
  test("arrange, autoOrient, assemble, and clipboard discard snapshots on failure and ignore superseded sessions", async () => {
    const store = createFakeStore({
      plater: null,
      scene: null,
      currentPlate: 0,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      clipboardKind: "objects",
      arrange: { settings: { distance: 6 }, model: { key: "", defaults: { distance: 6 } } },
      arranging: false,
      arrangeError: undefined,
      orienting: false,
      orientError: undefined,
      loadingFile: false,
      plateSlices: {},
      plateErrors: {},
      slice: { status: "idle" },
    });

    let taken = 0;
    let discarded = 0;
    mock.module("../app/src/state/store.ts", () => ({
      useApp: store,
      invalidatedSlices: () => ({ plateSlices: {}, plateErrors: {}, slice: { status: "idle" } }),
    }));
    mock.module("../app/src/state/actions.ts", () => ({ setSliceResult: () => undefined }));
    mock.module("../app/src/state/persistence.ts", () => ({
      storedConfig: {},
      saveConfig: () => undefined,
    }));
    mock.module("../app/src/state/undoRedo.ts", () => ({
      structuralEdit: (request) => request,
      takeSnapshot: () => {
        taken++;
      },
      discardSnapshot: async () => {
        discarded++;
      },
    }));

    const { arrange } = await import("../app/src/state/arrange.ts");
    const { autoOrient } = await import("../app/src/state/plates.ts");
    const { assembleSelection } = await import("../app/src/state/assemble.ts");
    const { cloneObjects, cutObjects, deleteSelection, pasteClipboard } = await import("../app/src/state/clipboard.ts");

    const makeScene = (tag) => ({
      format: "3mf",
      objects: [
        { id: 1, name: `${tag}-a`, instances: [{ id: [1, 0, 1] }], volumes: [{ id: 1 }] },
        { id: 2, name: `${tag}-b`, instances: [{ id: [2, 0, 2] }], volumes: [{ id: 2 }] },
      ],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
    });
    const makeLayout = (tag) => ({
      objects: [
        { id: 1, instances: [{ id: [1, 0, 1], tag }], volumes: [{ id: 1 }] },
        { id: 2, instances: [{ id: [2, 0, 2], tag }], volumes: [{ id: 2 }] },
      ],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
      wipeTower: [[], []],
    });

    // 1. Failing edits must discard their snapshot (taken === discarded).
    const failingPlater = {
      async selectPlate() {
        const { scene } = store.getState();
        return { objects: scene.objects, plates: scene.plates, wipeTower: [[], []] };
      },
      async arrange() {
        throw new Error("Plate 1 is locked");
      },
      async autoOrient() {
        throw new Error("orient failed");
      },
      async assemble() {
        throw new Error("assemble failed");
      },
      async cutSelection() {
        throw new Error("cut failed");
      },
      async pasteClipboard() {
        throw new Error("paste failed");
      },
      async cloneObjects() {
        throw new Error("clone failed");
      },
      async deleteSelection() {
        throw new Error("delete failed");
      },
    };
    store.reset({
      ...store.getState(),
      plater: failingPlater,
      scene: makeScene("orig"),
      filamentSelection: [{ object: 1 }, { object: 2 }],
      clipboardKind: "objects",
    });

    await arrange(0);
    expect(store.getState().arrangeError).toBe("Plate 1 is locked");
    expect(discarded).toBe(taken);

    await autoOrient(false);
    expect(store.getState().orientError).toBe("orient failed");
    expect(discarded).toBe(taken);

    await expect(assembleSelection()).rejects.toThrow("assemble failed");
    expect(discarded).toBe(taken);

    await expect(cutObjects([[0, 0]])).rejects.toThrow("cut failed");
    expect(discarded).toBe(taken);

    await expect(pasteClipboard()).rejects.toThrow("paste failed");
    expect(discarded).toBe(taken);

    await expect(cloneObjects([[0, 0]], 1, false)).rejects.toThrow("clone failed");
    expect(discarded).toBe(taken);

    await expect(deleteSelection()).rejects.toThrow("delete failed");
    expect(discarded).toBe(taken);

    // 2. Superseded session must not overwrite a newly opened session's scene.
    let releaseArrange;
    const arrangeGate = new Promise((resolve) => {
      releaseArrange = resolve;
    });
    const oldPlater = {
      async arrange() {
        await arrangeGate;
        return makeLayout("stale-old");
      },
    };
    const newPlater = { tag: "new" };
    const newScene = makeScene("fresh-new");
    store.reset({
      ...store.getState(),
      plater: oldPlater,
      scene: makeScene("old"),
      arranging: false,
    });

    const inflight = arrange();
    store.setState({ plater: newPlater, scene: newScene });
    releaseArrange();
    await inflight;

    expect(store.getState().scene).toBe(newScene);
  });
});
