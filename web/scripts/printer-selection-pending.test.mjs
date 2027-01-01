import { expect, mock, test } from "bun:test";

function createStore(initial) {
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
  };
}

test("printer choice never renders pending false with the previous printer's ready list", async () => {
  const oldPresets = { processes: ["procA"], filaments: ["FA"], diagnostics: [], missing_parents: [] };
  const store = createStore({
    file: { kind: "stl-batch", name: "a.stl", files: [], choices: {} },
    scene: null,
    presetSelection: { printer: "A", process: "procA", filaments: ["FA"] },
    compatible: { status: "done", presets: oldPresets, filamentInfo: new Map() },
    printerSelectionPending: false,
    installedFilaments: new Set(["FA", "FB"]),
    processDraft: {},
    filamentDrafts: {},
    printerDraft: {},
    slice: { status: "idle" },
    preferences: { rememberPrinterConfig: true, autoCalculateFlush: "none" },
    systemPrinters: [{ name: "A" }],
    presetImports: [],
    installedPrinters: null,
    vendors: [],
  });
  let release;
  const newPresets = { processes: ["procB"], filaments: ["FB"], diagnostics: [], missing_parents: [] };
  const catalog = {
    compatiblePrint: async () => "procB",
    filterCompatible: () =>
      new Promise((resolve) => {
        release = () => resolve(newPresets);
      }),
    selectCompatibleFilaments: async () => ["FB"],
    normalizeFilamentSlots: async (_p, project) => ({ filaments: project.filaments }),
    presetValues: async () => [{}],
    presetInfo: async () => ({ base: "B" }),
  };
  mock.module("../app/src/state/store.ts", () => ({
    useApp: store,
    invalidatedSlices: () => ({}),
  }));
  mock.module("../app/src/state/presetCatalog.ts", () => ({
    presetCatalog: async () => catalog,
    addImportFiles: () => {},
    collidingSavedProcess: () => undefined,
    deleteSavedPreset: async () => true,
    importedNames: () => new Set(),
    publishProcess: async () => {},
    restoreSavedProcesses: async () => {},
    startupPresetCatalog: async () => catalog,
    updateInstalledFilaments: async () => {},
    updateSystemPrinters: async () => {},
    warmProjectPresetBundle: async () => {},
  }));
  mock.module("../app/src/state/persistence.ts", () => ({
    storedConfig: { printers: {}, printer: null },
    storedConfigExists: true,
    saveConfig: () => {},
    saveImports: async () => [],
    loadImports: async () => [],
    deleteImport: async () => {},
  }));
  mock.module("../app/src/state/presetPersistence.ts", () => ({
    rememberedSelection: () => ({ process: "procB", filaments: ["FB"], project: {} }),
    projectFilamentState: () => ({}),
    saveSelection: () => {},
  }));
  mock.module("../app/src/state/presetSlice.ts", () => ({ overrideTokens: async () => ({}) }));
  mock.module("../app/src/state/flushingVolumes.ts", () => ({
    recalculatedProject: async () => undefined,
    recalculateFlushingVolumes: async () => {},
  }));
  mock.module("../app/src/state/filamentQueue.ts", () => ({
    queueFilamentEdit: (run) => run(),
    filamentPicksCommitted: async () => {},
  }));
  mock.module("../app/src/state/preferenceActions.ts", () => ({
    currentPreferences: () => ({ rememberPrinterConfig: true, autoCalculateFlush: "none" }),
  }));
  mock.module("../app/src/state/nozzleCount.ts", () => ({ seedNozzleCount: async () => {} }));
  mock.module("../app/src/state/printer.ts", () => ({
    updatePrinterPanel: async () => {},
    printerBedType: () => "Cool Plate",
  }));
  mock.module("../app/src/state/presetSwitch.ts", () => ({
    confirmPrinterLeave: async () => ({ allowed: true, processDraft: {}, filamentDrafts: {} }),
    confirmFilamentSwitch: async () => ({ allowed: true, filamentDrafts: {} }),
    confirmProcessDependentLeave: async () => ({ allowed: true, filamentDrafts: {} }),
    confirmProcessLeave: async () => ({ allowed: true, processDraft: {}, filamentDrafts: {} }),
  }));
  mock.module("../app/src/state/slicer.ts", () => ({ slicer: {} }));
  mock.module("../app/src/state/canonical.ts", () => ({ canonical: (v) => JSON.stringify(v) }));
  mock.module("../app/src/state/unsavedChanges.ts", () => ({ currentFilamentDraft: () => null }));
  mock.module("../app/src/state/extruders.ts", () => ({ selectionExtruders: () => ({}) }));
  mock.module("../app/src/sidebar/options.ts", () => ({ firstString: () => "" }));
  mock.module("../app/src/state/projectPresets.ts", () => ({ FILAMENT_LIBRARY: [] }));

  const { selectPrinter, sessionRestored } = await import("../app/src/state/presets.ts");
  await sessionRestored;
  store.setState({
    presetSelection: { printer: "A", process: "procA", filaments: ["FA"] },
    compatible: { status: "done", presets: oldPresets, filamentInfo: new Map() },
    printerSelectionPending: false,
  });
  const states = [];
  store.subscribe((state) => states.push(state));
  const pending = selectPrinter("B", undefined, true, false);
  await Promise.resolve();
  for (let i = 0; !release && i < 100; i++) await new Promise((resolve) => setTimeout(resolve, 0));
  expect(typeof release).toBe("function");
  const gap = states.filter(
    (state) =>
      state.printerSelectionPending === false &&
      state.compatible?.status === "done" &&
      state.compatible?.presets?.processes?.includes("procA"),
  );
  release();
  await pending;
  expect(gap).toEqual([]);
});
