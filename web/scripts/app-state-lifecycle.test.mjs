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
      const prev = state;
      state = { ...next };
      for (const listener of listeners) listener(state, prev);
    },
  };
}

/**
 * Failure inventory for undo/redo, concurrent session imports, catalog build, and post-modal split:
 * 1. `undo()` / `redo()` mutates `active` and pushes a redo capture before `loadSnapshot` settles,
 *    with no concurrency lock, no error rollback, and no stale-session guard.
 * 2. Concurrent `addGeometryBatch` on the empty page / `importStepFile` / `newProject` lack a shared
 *    generation guard so a slower earlier import overwrites a newer session and frees it, and a failing
 *    `keepNozzleCount` leaks `previous`.
 * 3. `syncCatalog` leaks the `PresetCatalog` handle if `addVendor` rejects.
 * 4. `splitToObjects` invokes `takeSnapshot` and `plater.splitToObjects` after the user modal even
 *    if the active `plater` was replaced while awaiting the prompt.
 */
describe("app state undo/redo, session import, catalog, and split lifecycle", () => {
  test("guards undo/redo, concurrent imports, catalog failures, and post-modal splits", async () => {
    const store = createFakeStore({
      plater: null,
      file: null,
      scene: null,
      currentPlate: 0,
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      presetSelection: null,
      vendors: ["BBL"],
      installedPrinters: null,
      presetImports: [],
      loadingFile: false,
      arranging: false,
      slice: { status: "idle" },
      splitAutoDropPrompt: null,
      splitMessage: undefined,
      loadError: undefined,
    });

    const createdCatalogs = [];
    let failAddVendor = false;
    const stlGates = new Map();
    const stepGates = new Map();
    const createdPlaters = [];
    const readGeometry = [];
    const discardedGeometry = [];
    let nextEmptyTag = null;
    let failKeepNozzle = false;

    const makePlater = (tag, gateMap) => {
      const handle = {
        tag,
        freed: 0,
        async setInstalledVendors() {},
        async scene() {
          const gate = gateMap.get(tag);
          if (gate) await gate;
          return {
            format: "stl",
            objects: [{ id: 1, name: tag, instances: [{ id: [1, 0, 1] }], volumes: [{ id: 1 }] }],
            plates: [{ id: 1, instances: [[1, 0, 1]] }],
          };
        },
        free() {
          this.freed++;
        },
      };
      createdPlaters.push(handle);
      return handle;
    };

    const fakeSlicer = {
      async printConfigDef() {
        return { options: [] };
      },
      async optionScopes() {
        return { object: [], part: [], heightRange: [] };
      },
      async readModelFileGeometry(_bytes, name) {
        readGeometry.push(name);
        return { handleId: readGeometry.length, info: { objectNames: [name], colorsDropped: false } };
      },
      async discardModelFile(handleId) {
        discardedGeometry.push(handleId);
      },
      async createPlaterSessionEmptyWithProfiles() {
        return makePlater(nextEmptyTag ?? readGeometry.at(-1), stlGates);
      },
      async createPlaterSessionFromStep(_bytes, name) {
        return makePlater(name, stepGates);
      },
      async createPresetCatalog() {
        const handle = {
          freed: 0,
          async addVendor() {
            if (failAddVendor) throw new Error("bad vendor json");
          },
          async setInstalledPrinters() {},
          async loadPresetBundle() {},
          free() {
            this.freed++;
          },
        };
        createdCatalogs.push(handle);
        return handle;
      },
    };

    mock.module("../app/src/state/store.ts", () => ({
      useApp: store,
      invalidatedSlices: () => ({ plateSlices: {}, plateErrors: {}, slice: { status: "idle" } }),
    }));
    mock.module("../app/src/state/slicer.ts", () => ({ slicer: fakeSlicer }));
    mock.module("../app/src/state/persistence.ts", () => ({
      storedConfig: { printers: {} },
      storedConfigExists: true,
      loadImports: async () => [],
      loadSavedProcesses: () => [],
      saveConfig: () => undefined,
      saveImports: async () => [],
      deleteImport: async () => undefined,
      saveProcessDocuments: () => undefined,
    }));
    mock.module("../app/src/state/arrange.ts", () => ({
      loadArrangeSettings: async () => undefined,
      readArrangeSettings: async () => null,
    }));
    mock.module("../app/src/state/nozzleCount.ts", () => ({
      keepNozzleCount: async () => {
        if (failKeepNozzle) throw new Error("nozzle handoff failed");
      },
      seedNozzleCount: async () => undefined,
    }));
    mock.module("../app/src/state/printer.ts", () => ({
      updatePrinterPanel: async () => undefined,
      printerBedType: () => undefined,
    }));
    mock.module("../app/src/state/presets.ts", () => ({
      sessionRestored: Promise.resolve(),
      filamentPicksCommitted: async () => undefined,
      installVendors: async () => undefined,
      updateCompatible: async () => undefined,
      selectPrinter: async () => undefined,
      presetSliceBlocker: () => undefined,
    }));
    mock.module("../app/src/state/processDraft.ts", () => ({
      setProcessOverride: () => undefined,
    }));
    mock.module("../app/src/state/engineRecovery.ts", () => ({ recoverSession: async () => undefined }));
    mock.module("../app/src/state/stlSession.ts", () => ({
      stlSessionOpened: () => Promise.resolve(),
      rememberOpenedModelSession: () => undefined,
    }));
    mock.module("../app/src/state/threeMfImport.ts", () => ({
      importThreeMf: async () => null,
      currentThreeMfRequest: async () => ({ selection: null }),
      importMessage: () => undefined,
      GEOMETRY_PRESETS_REQUIRED: "",
    }));
    mock.module("../app/src/state/presetSlice.ts", () => ({
      overrideTokens: async () => ({}),
      sliceWithPresets: async () => ({}),
    }));
    mock.module("../app/src/state/gcodeExport.ts", () => ({
      download: () => undefined,
      exportAllGcode: () => undefined,
      exportGcode: () => undefined,
      gcodeFileName: () => "plate.gcode",
      setSliceResult: () => undefined,
    }));
    mock.module("../app/src/state/previewActions.ts", () => ({
      moveLayerThumb: () => undefined,
      setPreview: () => undefined,
      stepLayers: () => undefined,
      stepTopLayer: () => undefined,
      toggleGcodeWindow: () => undefined,
      toggleOneLayer: () => undefined,
    }));
    mock.module("../app/src/state/typedSettings.ts", () => ({ decodeSettings: async () => null }));
    mock.module("@ares-slicer/wasm", () => ({
      SliceFailureError: class SliceFailureError extends Error {},
    }));
    mock.module("@ares-slicer/profiles", () => ({
      loadVendorJson: async () => "{}",
    }));

    const undoRedo = await import("../app/src/state/undoRedo.ts");
    const { addGeometryBatch } = await import("../app/src/state/loadGeometry.ts");
    const { importStepFile } = await import("../app/src/state/stepImport.ts");
    const { newProject } = await import("../app/src/state/actions.ts");
    const { presetCatalog } = await import("../app/src/state/presetCatalog.ts");
    const { splitToObjects } = await import("../app/src/state/platerOps.ts");

    const makeScene = (tag) => ({
      format: "3mf",
      objects: [{ id: 1, name: tag, instances: [{ id: [1, 0, 1], auto_drop: true }], volumes: [{ id: 1 }] }],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
    });
    const makeLayout = (tag) => ({
      objects: [{ id: 1, instances: [{ id: [1, 0, 1], tag }], volumes: [{ id: 1 }] }],
      plates: [{ id: 1, instances: [[1, 0, 1]] }],
      wipeTower: [[], []],
    });

    // 1a. undo() failure rolls back speculative redo capture and keeps canUndo() true.
    let nextSnap = 1;
    const droppedSnaps = [];
    const undoPlater = {
      takeSnapshot: () => nextSnap++,
      dropSnapshots: async (ids) => {
        droppedSnaps.push(...ids);
      },
      loadSnapshot: async () => {
        throw new Error("snapshot corrupt");
      },
    };
    store.reset({
      ...store.getState(),
      plater: undoPlater,
      scene: makeScene("s0"),
      selectedObject: 1,
    });
    undoRedo.takeSnapshot("edit-1");
    await expect(undoRedo.undo()).rejects.toThrow("snapshot corrupt");
    expect(undoRedo.canUndo()).toBe(true);
    expect(undoRedo.canRedo()).toBe(false);
    expect(droppedSnaps).toEqual([2]);

    // 1b. undo() superseded by session switch must not overwrite new session.
    let releaseUndo;
    const undoGate = new Promise((resolve) => {
      releaseUndo = resolve;
    });
    const oldUndoPlater = {
      takeSnapshot: () => nextSnap++,
      dropSnapshots: async () => undefined,
      loadSnapshot: async () => {
        await undoGate;
        return makeLayout("stale-undo");
      },
    };
    const freshScene = makeScene("fresh-after-switch");
    store.reset({ ...store.getState(), plater: oldUndoPlater, scene: makeScene("old-undo"), selectedObject: 1 });
    undoRedo.takeSnapshot("edit-old");
    const inflightUndo = undoRedo.undo();
    // Concurrent undo click while restoring must be ignored.
    expect(undoRedo.canUndo()).toBe(false);
    store.setState({ plater: { tag: "new-session" }, scene: freshScene, selectedObject: null });
    releaseUndo();
    await inflightUndo;
    expect(store.getState().scene).toBe(freshScene);
    expect(store.getState().selectedObject).toBeNull();

    // 2a. Concurrent addGeometryBatch on the empty page (slow) vs importStepFile (fast): fast wins, slow is freed.
    let releaseSlowStl;
    stlGates.set(
      "slow.stl",
      new Promise((resolve) => {
        releaseSlowStl = resolve;
      }),
    );
    const importStl = (name) =>
      addGeometryBatch(
        [{ file: new File([new Uint8Array([1, 2, 3])], name), kind: "model" }],
        false,
        true,
        null,
        null,
        null,
        0,
        { nameProject: false },
      );
    store.setState({
      plater: null,
      scene: null,
      presetSelection: { printer: "printer", process: "process", filaments: ["filament"] },
    });
    const slowImport = importStl("slow.stl");
    await new Promise((resolve) => setTimeout(resolve, 10));
    await importStepFile({ name: "fast.step", bytes: new Uint8Array([4, 5, 6]) }, {});
    const fastPlater = createdPlaters.find((p) => p.tag === "fast.step");
    const slowPlater = createdPlaters.find((p) => p.tag === "slow.stl");
    expect(store.getState().plater).toBe(fastPlater);
    releaseSlowStl();
    await slowImport;
    expect(store.getState().plater).toBe(fastPlater);
    expect(fastPlater.freed).toBe(0);
    expect(slowPlater.freed).toBe(1);
    expect(discardedGeometry).toEqual([1]);

    // 2a'. newProject() while the empty-page batch is in flight cancels it.
    let releaseCancelledStl;
    stlGates.set(
      "cancelled.stl",
      new Promise((resolve) => {
        releaseCancelledStl = resolve;
      }),
    );
    store.setState({ plater: null, scene: null });
    const cancelledStl = importStl("cancelled.stl");
    await new Promise((resolve) => setTimeout(resolve, 10));
    nextEmptyTag = "empty";
    await newProject();
    nextEmptyTag = null;
    const emptyAfterCancel = createdPlaters.at(-1);
    expect(emptyAfterCancel.tag).toBe("empty");
    expect(store.getState().plater).toBe(emptyAfterCancel);
    releaseCancelledStl();
    await cancelledStl;
    expect(store.getState().plater).toBe(emptyAfterCancel);
    expect(store.getState().loadingFile).toBe(false);
    expect(createdPlaters.find((p) => p.tag === "cancelled.stl").freed).toBe(1);

    // 2b. newProject() while importStepFile is in flight cancels the import and frees its handle.
    let releaseCancelledStep;
    stepGates.set(
      "cancelled.step",
      new Promise((resolve) => {
        releaseCancelledStep = resolve;
      }),
    );
    const cancelledImport = importStepFile({ name: "cancelled.step", bytes: new Uint8Array([7]) }, {});
    await new Promise((resolve) => setTimeout(resolve, 10));
    nextEmptyTag = "empty";
    await newProject();
    nextEmptyTag = null;
    const emptyAfterStep = createdPlaters.at(-1);
    expect(emptyAfterStep.tag).toBe("empty");
    expect(store.getState().plater).toBe(emptyAfterStep);
    releaseCancelledStep();
    await cancelledImport;
    const cancelledPlater = createdPlaters.find((p) => p.tag === "cancelled.step");
    expect(store.getState().plater).toBe(emptyAfterStep);
    expect(cancelledPlater.freed).toBe(1);

    // 2c. keepNozzleCount throwing during import handoff still frees previous PlaterSession.
    const prevPlater = {
      tag: "prev",
      freed: 0,
      free() {
        this.freed++;
      },
    };
    store.setState({ plater: prevPlater });
    failKeepNozzle = true;
    await importStepFile({ name: "handoff.step", bytes: new Uint8Array([9]) }, {});
    failKeepNozzle = false;
    expect(prevPlater.freed).toBe(1);

    // 3. presetCatalog.syncCatalog frees PresetCatalog if addVendor fails.
    failAddVendor = true;
    store.setState({ vendors: ["BBL", "Creality"] });
    await expect(presetCatalog()).rejects.toThrow("bad vendor json");
    failAddVendor = false;
    expect(createdCatalogs.at(-1).freed).toBe(1);

    // 4. splitToObjects ignores session replacement during splitAutoDropPrompt modal.
    let oldSplitCalled = 0;
    let newSnapTaken = 0;
    const splitOldPlater = {
      async wouldSplitLeaveFloatingParts() {
        return true;
      },
      takeSnapshot() {
        return 99;
      },
      async splitToObjects() {
        oldSplitCalled++;
        return makeLayout("old-split");
      },
    };
    const splitNewPlater = {
      takeSnapshot() {
        newSnapTaken++;
        return 100;
      },
    };
    store.reset({
      ...store.getState(),
      plater: splitOldPlater,
      scene: makeScene("split-old"),
      splitAutoDropPrompt: null,
    });
    const splitPromise = splitToObjects(0);
    await new Promise((resolve) => setTimeout(resolve, 10));
    const respond = store.getState().splitAutoDropPrompt;
    expect(typeof respond).toBe("function");
    store.setState({ plater: splitNewPlater, scene: makeScene("split-new") });
    respond(true);
    await splitPromise;
    expect(oldSplitCalled).toBe(0);
    expect(newSnapTaken).toBe(0);
  });
});
