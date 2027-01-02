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
 * Failure inventory for remaining plater-edit snapshot rollback and stale-session guards:
 * 1. `plates.ts` async edits (`setInstancePosition`, `addPlate`, `mirrorInstance`,
 *    `resetInstanceScale`, `deleteObject`, `selectPlate`, etc.) leave orphan snapshots on error
 *    and apply stale layouts onto a newly opened session if `plater` changed mid-flight.
 * 2. `printable.ts`, `filamentAssignment.ts`, `colorPainting.ts`, `layerHeight.ts`, and
 *    `spiralVase.ts` leave orphan snapshots on failure; `printable.ts`, `spiralVase.ts`,
 *    `alignOps.ts`, `fillBedOps.ts`, `plateGrouping.ts`, and `plateSequences.ts` lack
 *    post-await `plater` session guards.
 */
describe("remaining plater-edit snapshot rollback and stale-session guards", () => {
  test("rolls back failed snapshots and skips stale session writes across all edit modules", async () => {
    const store = createFakeStore({
      plater: null,
      file: { kind: "stl-batch", name: "a.stl", files: [], choices: {} },
      scene: null,
      currentPlate: 0,
      selectedObject: 1,
      selectedInstance: null,
      filamentSelection: [],
      presetSelection: null,
      overrides: {},
      processDraft: {},
      arrange: null,
      arrangeError: undefined,
      loadingFile: false,
      arranging: false,
      plateSlices: {},
      plateErrors: {},
      plateGrouping: null,
      slice: { status: "idle" },
    });

    let taken = 0;
    let discarded = 0;
    mock.module("../app/src/state/store.ts", () => ({
      useApp: store,
      invalidatedSlices: () => ({ plateSlices: {}, plateErrors: {}, slice: { status: "idle" } }),
    }));
    mock.module("../app/src/state/actions.ts", () => ({ setSliceResult: () => undefined }));
    mock.module("../app/src/state/undoRedo.ts", () => ({
      takeSnapshot: () => {
        taken++;
      },
      discardSnapshot: async () => {
        discarded++;
      },
    }));
    mock.module("../app/src/state/presetCatalog.ts", () => ({ presetCatalog: async () => ({}) }));
    mock.module("../app/src/state/persistence.ts", () => ({ storedConfig: {}, saveConfig: () => undefined }));
    mock.module("../app/src/state/presetSlice.ts", () => ({
      overrideTokens: async () => ({}),
      profileSliceRequest: async () => ({ profiles: {}, request: {} }),
    }));
    mock.module("../app/src/state/extruders.ts", () => ({
      extruderState: () => ({ map: [1], storedMap: ["1"], volumeTypes: [] }),
      isDual: () => false,
    }));
    mock.module("../app/src/state/slicer.ts", () => ({ slicer: {} }));
    mock.module("zustand", () => ({
      create: (init) => {
        let s = init(() => undefined);
        return {
          getState: () => s,
          setState: (p) => {
            s = { ...s, ...(typeof p === "function" ? p(s) : p) };
          },
        };
      },
    }));

    const plates = await import("../app/src/state/plates.ts");
    const printable = await import("../app/src/state/printable.ts");
    const filament = await import("../app/src/state/filamentAssignment.ts");
    const colorPainting = await import("../app/src/state/colorPainting.ts");
    const layerHeight = await import("../app/src/state/layerHeight.ts");
    const spiralVase = await import("../app/src/state/spiralVase.ts");
    const alignOps = await import("../app/src/state/alignOps.ts");
    const fillBedOps = await import("../app/src/state/fillBedOps.ts");
    const plateGrouping = await import("../app/src/state/plateGrouping.ts");
    const plateSequences = await import("../app/src/state/plateSequences.ts");

    const makeScene = (tag) => ({
      format: "3mf",
      objects: [{ id: 1, name: tag, instances: [{ id: [1, 0, 1] }], volumes: [{ id: 1 }] }],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
    });
    const makeLayout = (tag) => ({
      objects: [{ id: 1, instances: [{ id: [1, 0, 1], tag }], volumes: [{ id: 1 }] }],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
      wipeTower: [[], []],
    });

    // 1. Failing edits must discard their snapshot (discarded === taken).
    const fail = (msg) => async () => {
      throw new Error(msg);
    };
    const failingPlater = {
      addPlate: fail("addPlate failed"),
      setPosition: fail("setPosition failed"),
      mirror: fail("mirror failed"),
      setScale: fail("setScale failed"),
      deleteObject: fail("deleteObject failed"),
      togglePrintable: fail("togglePrintable failed"),
      setPrintable: fail("setPrintable failed"),
      toggleAutoDrop: fail("toggleAutoDrop failed"),
      setAutoDrop: fail("setAutoDrop failed"),
      remapFilaments: fail("remap failed"),
      setFilament: fail("setFilament failed"),
      paintFacets: fail("paint failed"),
      erasePaint: fail("erase failed"),
      editLayerHeightProfile: async (_obj, edit) => {
        if (edit.op === "brushStart")
          return { profile: new Float64Array([10, 0.2, 0.3, 0, 0, 0.2]), hasVariableLayer: false };
        throw new Error(`lh ${edit.op} failed`);
      },
      setPlateSpiralMode: fail("spiral failed"),
    };
    store.reset({
      ...store.getState(),
      plater: failingPlater,
      scene: makeScene("orig"),
      selectedObject: 1,
    });

    await expect(plates.addPlate()).rejects.toThrow("addPlate failed");
    expect(discarded).toBe(taken);
    await expect(plates.setInstancePosition({ object: 0, instance: 0 }, 0, 10)).rejects.toThrow("setPosition failed");
    expect(discarded).toBe(taken);
    await expect(plates.mirrorInstance({ object: 0, instance: 0 }, 0)).rejects.toThrow("mirror failed");
    expect(discarded).toBe(taken);
    await expect(plates.resetInstanceScale({ object: 0, instance: 0 }, true)).rejects.toThrow("setScale failed");
    expect(discarded).toBe(taken);
    await expect(plates.deleteObject(0)).rejects.toThrow("deleteObject failed");
    expect(discarded).toBe(taken);

    await expect(printable.togglePrintable({ object: 0 })).rejects.toThrow("togglePrintable failed");
    expect(discarded).toBe(taken);
    await expect(printable.setPrintable([0], false)).rejects.toThrow("setPrintable failed");
    expect(discarded).toBe(taken);
    await expect(printable.toggleAutoDrop([0])).rejects.toThrow("toggleAutoDrop failed");
    expect(discarded).toBe(taken);
    await expect(printable.setAutoDrop([0], true)).rejects.toThrow("setAutoDrop failed");
    expect(discarded).toBe(taken);

    await expect(filament.remapFilaments(0, [1])).rejects.toThrow("remap failed");
    expect(discarded).toBe(taken);
    await expect(filament.assignFilament({ targets: [{ object: 1 }] }, 1)).rejects.toThrow("setFilament failed");
    expect(discarded).toBe(taken);

    await expect(
      colorPainting.paintPress({ object: 0, volume: 0, triangle: 0, hit: [0, 0, 0], erase: false }),
    ).rejects.toThrow("paint failed");
    expect(discarded).toBe(taken);
    await expect(colorPainting.eraseAllPaint(0)).rejects.toThrow("erase failed");
    expect(discarded).toBe(taken);

    await expect(layerHeight.editLayerHeightProfile({ op: "adaptive", quality: 0.5, radius: 5 })).rejects.toThrow(
      "lh adaptive failed",
    );
    expect(discarded).toBe(taken);
    const brush = await layerHeight.openLayerHeightBrush();
    await expect(brush.reset()).rejects.toThrow("lh reset failed");
    expect(discarded).toBe(taken);
    await expect(brush.accept()).rejects.toThrow("lh brushAccept failed");
    expect(discarded).toBe(taken);

    await expect(spiralVase.applyPlateSpiralMode(0, true)).rejects.toThrow("spiral failed");
    expect(discarded).toBe(taken);

    // 2. Superseded sessions must not overwrite the new session's scene, plates, or errors.
    let release;
    const makeGate = () =>
      new Promise((resolve) => {
        release = resolve;
      });
    const freshScene = makeScene("fresh-new");
    const newPlater = { tag: "new" };

    // 2a. plates.setInstancePosition superseded
    const gatePos = makeGate();
    store.reset({
      ...store.getState(),
      plater: {
        setPosition: async () => {
          await gatePos;
          return makeLayout("stale-pos");
        },
      },
      scene: makeScene("old-pos"),
    });
    const posPromise = plates.setInstancePosition({ object: 0, instance: 0 }, 0, 5);
    store.setState({ plater: newPlater, scene: freshScene });
    release();
    await posPromise;
    expect(store.getState().scene).toBe(freshScene);

    // 2b. printable.togglePrintable superseded
    const gatePrint = makeGate();
    store.reset({
      ...store.getState(),
      plater: {
        togglePrintable: async () => {
          await gatePrint;
          return makeLayout("stale-print");
        },
      },
      scene: makeScene("old-print"),
    });
    const printPromise = printable.togglePrintable({ object: 0 });
    store.setState({ plater: newPlater, scene: freshScene });
    release();
    await printPromise;
    expect(store.getState().scene).toBe(freshScene);

    // 2c. alignOps.alignInstances superseded
    const gateAlign = makeGate();
    store.reset({
      ...store.getState(),
      plater: {
        alignInstances: async () => {
          await gateAlign;
          return makeLayout("stale-align");
        },
      },
      scene: makeScene("old-align"),
    });
    const alignPromise = alignOps.alignInstances([[0, 0]], "left", "selection", "world");
    store.setState({ plater: newPlater, scene: freshScene });
    release();
    await alignPromise;
    expect(store.getState().scene).toBe(freshScene);

    // 2d. fillBedOps.fillBedWithCopies superseded during arrangeSettings() must not take snapshot
    const gateFill = makeGate();
    const takenBeforeFill = taken;
    store.reset({
      ...store.getState(),
      plater: {
        arrangeSettings: async () => {
          await gateFill;
          return { defaults: { distance: 6 } };
        },
        fillBedWithCopies: async () => makeLayout("stale-fill"),
      },
      scene: makeScene("old-fill"),
      arrange: null,
    });
    const fillPromise = fillBedOps.fillBedWithCopies(0, 0);
    store.setState({ plater: newPlater, scene: freshScene });
    release();
    await fillPromise;
    expect(taken).toBe(takenBeforeFill);
    expect(store.getState().scene).toBe(freshScene);

    // 2e. spiralVase.applyPlateSpiralMode superseded
    const gateSpiral = makeGate();
    store.reset({
      ...store.getState(),
      plater: {
        setPlateSpiralMode: async () => {
          await gateSpiral;
          return makeLayout("stale-spiral");
        },
      },
      scene: makeScene("old-spiral"),
    });
    const spiralPromise = spiralVase.applyPlateSpiralMode(0, true);
    store.setState({ plater: newPlater, scene: freshScene });
    release();
    await spiralPromise;
    expect(store.getState().scene).toBe(freshScene);

    // 2f. plateGrouping & plateSequences superseded must not invalidate new session's plateSlices
    const gateGroup = makeGate();
    const freshSlice = { status: "done", gcode: new Uint8Array([1]) };
    store.reset({
      ...store.getState(),
      plater: {
        setPlateFilamentGrouping: async () => {
          await gateGroup;
        },
      },
      plateSlices: { 0: freshSlice },
      slice: freshSlice,
    });
    const groupPromise = plateGrouping.writePlateGrouping(
      { plate: 0, mode: "Auto", realMaps: [1], maps: [1], used: [1] },
      "Manual",
      [2],
    );
    store.setState({ plater: newPlater, plateSlices: { 0: freshSlice }, slice: freshSlice });
    release();
    await groupPromise;
    expect(store.getState().plateSlices[0]).toBe(freshSlice);

    const gateSeq = makeGate();
    store.reset({
      ...store.getState(),
      plater: {
        setPlateFilamentSequences: async () => {
          await gateSeq;
          return true;
        },
      },
      plateSlices: { 0: freshSlice },
      slice: freshSlice,
    });
    const seqPromise = plateSequences.applyPlateSequences(0, { firstLayer: [1], otherLayers: [] });
    store.setState({ plater: newPlater, plateSlices: { 0: freshSlice }, slice: freshSlice });
    release();
    await seqPromise;
    expect(store.getState().plateSlices[0]).toBe(freshSlice);
  });
});
