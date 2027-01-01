import { sliceAll, SliceFailureError } from "@ares-slicer/wasm";
import type { PlaterSession, SliceAllRequest, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { loadArrangeSettings, readArrangeSettings } from "./arrange";
import { importThreeMf, importMessage, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { importModelFile } from "./modelImport";
import { isThreeMfFile } from "./modelFiles";
import { projectStem } from "./fileNames";
import { resetLayerRangeState, selectObjectState } from "./layerRanges";
import { loadedObjectsSelection } from "./selection";
import { setSelectionMode } from "./selectionMode";
import { currentPreferences } from "./preferenceActions";
import { storedConfig } from "./persistence";
import { setOverride } from "./overrideEdits";
import { presetCatalog } from "./presetCatalog";
import { addRecentProject, recentError } from "./recentFiles";
import { markProjectClean } from "./projectDirty";
import {
  filamentPicksCommitted,
  installVendors,
  presetSliceBlocker,
  printerBaseName,
  selectPrinter,
  sessionRestored,
  updateCompatible,
} from "./presets";
import { saveProjectSelection, withoutProject } from "./presetPersistence";
import { overrideTokens, presetEdits, profileSliceRequest, sliceWithPresets } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { stlSessionOpened } from "./stlSession";
import { beginSessionImport, cancelSessionImports, handOffPreviousSession } from "./importSession";
import { invalidValuesWarning, substitutionDialog } from "./loadText";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { decodeSettings } from "./typedSettings";
import { allPlatesState } from "./allPlatesState";
import { flushEmbossText } from "./embossController";
import { showNotice } from "./unsavedChanges";
import { liveValidationHasError } from "./liveValidation";
import { sliceEngines } from "./sliceEngines";
import { applySliceOutcome } from "./sliceOutcome";
import { useApp } from "./store";
import { firstString, stringList } from "../sidebar/options";
export { setMode, setTheme, showFieldError } from "./appearance";

const configDefs = slicer.printConfigDef().then(({ options }) => {
  const defs = new Map(options.map((def) => [def.key, def]));
  // The startup selection reads them (printerBedType).
  useApp.setState({ configDefs: defs });
  return defs;
});
const optionScopes = slicer.optionScopes().then((scopes) => {
  useApp.setState({ optionScopes: scopes });
  return scopes;
});
// GUI_App::on_init_inner shows the main frame only after load_presets selected the stored presets
// (GUI_App.cpp:3713): the app reads ready, which opens files to the user, after the startup selection.
// presets.ts evaluates after this module (it imports printer.ts, which imports this one), so the
// restore promise is read once the definitions arrive.
Promise.all([configDefs, optionScopes])
  .then(() => sessionRestored)
  .then(
    () => {
      useApp.setState({ engine: "ready" });
      void recoverSession();
    },
    (error: Error) => useApp.setState({ engine: "error", engineError: error.message }),
  );

const OPEN_AS_PROJECT = 30;

export async function importFile(file: File, strategy = OPEN_AS_PROJECT) {
  if (!isThreeMfFile(file.name)) {
    await importModelFile(file);
    return;
  }
  const isCurrent = beginSessionImport();
  useApp.setState({
    loadingFile: true,
    loadError: undefined,
    loadWarning: undefined,
    invalidValues: undefined,
    plateInfoNotice: undefined,
    exportFinishedNotice: undefined,
    saveError: undefined,
    exportError: undefined,
  });
  let pending: PlaterSession | null = null;
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    // GUI_App::on_init_inner selects the stored presets before the plater takes a file (GUI_App.cpp:3713).
    await sessionRestored;
    // A pending filament pick commits before the load reads the selection, as its event ends before this one.
    await filamentPicksCommitted();
    if (!isCurrent()) return;
    const imported = /\.3mf$/i.test(file.name) ? await importThreeMf(bytes, file.name, strategy) : null;
    const plater = imported?.session ?? null;
    pending = plater;
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }
    if (plater) await installVendors(plater);
    const scene = plater ? await plater.scene() : await slicer.loadScene(bytes, file.name);
    const invalidValues = plater ? invalidValuesWarning(await plater.invalidValues()) : undefined;
    const substitutions = scene.substitutedSettings ?? [];
    const typedSettings = scene.settings && (await decodeSettings(await configDefs, scene.settings));
    const arrange = plater ? await readArrangeSettings(plater) : null;
    // A 3MF's config replaces the current presets (Plater.cpp:9514-9515, :9623).
    const projectPresets = imported?.info.effective_strategy === "project";
    const replacedPrinter = projectPresets ? useApp.getState().presetSelection : null;
    const previousPrinterBase = replacedPrinter
      ? (replacedPrinter.printerBase ?? (await printerBaseName(replacedPrinter.printer)))
      : "";
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }
    const previous = useApp.getState().plater;
    const selection = useApp.getState().presetSelection;
    const geometry = imported?.info.effective_strategy === "geometry";
    // The import replaces the scene; a replaced 3MF's project config, and the palette and flush data the selection
    // took from it, go with that scene as on New project (newProject below).
    const replacesProject = Boolean(useApp.getState().scene?.settings);
    // Plater.cpp:9451–9622 only loads the project presets and project config when config was loaded; any other file
    // adds its model only (Model::read_from_file, Plater.cpp:9835), so the selection keeps its palette and flush data.
    useApp.setState({
      presetSelection: projectPresets
        ? null
        : selection && replacesProject && !geometry
          ? withoutProject(selection)
          : selection,
      ...(projectPresets
        ? { compatible: null, printerPanel: null, processDraft: {}, printerDraft: {}, filamentDrafts: {} }
        : {}),
      file: { kind: "single", name: file.name, bytes },
      scene,
      sessionSettings: scene.settings ?? null,
      plater,
      currentPlate: 0,
      arrange,
      importMessage: imported ? importMessage(imported.info) : undefined,
      arrangeError: undefined,
      plateTicksError: undefined,
      orienting: false,
      orientError: undefined,
      plateSlices: {},
      plateErrors: {},
      allPlatesStats: false,
      typedSettings,
      ...loadedObjectsSelection(projectPresets ? [] : (scene?.objects ?? [])),
      ...resetLayerRangeState,
      optionJump: null,
      overrides: geometry ? useApp.getState().overrides : {},
      slice: { status: "idle" },
      loadWarning: undefined,
      invalidValues,
      plateInfoNotice: undefined,
      exportFinishedNotice: undefined,
      wipeTowerNotices: [],
      cgalFinishedNotice: null,
      paintingRemovedNotice: null,
      objectInfoLoad: scene?.objects[0]?.id ?? null,
    });
    pending = null;
    if (substitutions.length > 0) {
      const labels = new Map([...(await configDefs)].map(([key, def]) => [key, def.label]));
      const dialog = substitutionDialog(file.name, substitutions, labels);
      void showNotice(dialog.title, dialog.text);
    }
    if (strategy === 30) void addRecentProject(file.name, bytes).catch(recentError);
    // Any other file keeps the edited printer's nozzle stats.
    await handOffPreviousSession(plater, previous, Boolean(selection && !projectPresets));
    if (!isCurrent()) return;
    if (plater) await loadArrangeSettings(plater);
    if (!isCurrent()) return;
    if (plater) {
      const { selectPlate } = await import("./plates");
      await selectPlate(0);
    }
    if (!isCurrent()) return;
    // A model file keeps the selection, and its filament count can add slots.
    if (projectPresets) {
      if (scene.settings) saveProjectSelection(scene.settings);
      await selectPrinter(null);
      if (isCurrent()) await resetProjectNozzleTypes(previousPrinterBase, scene);
    } else if (!geometry && selection) await updateCompatible();
    else if (!selection) {
      await updatePrinterPanel();
      // Without a selection the open loads the project's own printer.
      if (isCurrent()) await seedNozzleCount();
    }
    if (isCurrent() && strategy === 30) {
      useApp.setState({ projectFile: projectStem(file.name, "Untitled") });
      markProjectClean();
    }
  } catch (error) {
    void pending?.free();
    if (!isCurrent()) return;
    const message = (error as Error).message;
    useApp.setState({
      loadError: message.endsWith("3MF geometry import requires explicit current profile selection")
        ? GEOMETRY_PRESETS_REQUIRED
        : message,
    });
  } finally {
    if (isCurrent()) useApp.setState({ loadingFile: false });
  }
}

/**
 * Plater::new_project (Plater.cpp:16064) with the Keep answer: the model, its plates and slices go, the
 * selected presets and their edits stay. An opened 3MF's own presets go with its scene.
 */
export async function newProject() {
  cancelSessionImports();
  await filamentPicksCommitted();
  const { plater, presetSelection: selection } = useApp.getState();
  useApp.setState({
    ...(selection ? { presetSelection: withoutProject(selection) } : { compatible: null, printerPanel: null }),
    file: null,
    scene: null,
    sessionSettings: null,
    plater: null,
    loadingFile: false,
    currentPlate: 0,
    arrange: null,
    arrangeError: undefined,
    plateTicksError: undefined,
    orienting: false,
    orientError: undefined,
    plateSlices: {},
    plateErrors: {},
    allPlatesStats: false,
    typedSettings: null,
    selectedObject: null,
    selectedInstance: null,
    filamentSelection: [],
    ...resetLayerRangeState,
    optionJump: null,
    spiralVasePrompt: null,
    slice: { status: "idle" },
    loadError: undefined,
    saveError: undefined,
    exportError: undefined,
    loadWarning: undefined,
    invalidValues: undefined,
    plateInfoNotice: undefined,
    exportFinishedNotice: undefined,
    cgalFinishedNotice: null,
    paintingRemovedNotice: null,
    objectInfoLoad: null,
  });
  void plater?.free();
  if (selection) await updateCompatible();
}
export function selectObject(id: number | null) {
  setSelectionMode("instance");
  useApp.setState(selectObjectState(id));
}
/** Slices the current plate ("Slice plate", BackgroundSlicingProcess::start in the worker). */
export async function slicePlate() {
  const { currentPlate, liveValidation } = useApp.getState();
  if (liveValidation?.plate === currentPlate && liveValidationHasError(liveValidation.result)) return;
  await slicePlates([currentPlate]);
}
/**
 * "Slice all" (Plater::priv::on_action_slice_all, Plater.cpp:10176-10197): selects and slices
 * each plate in turn, ending on the last; plates without instances have nothing to slice.
 */
export async function sliceAllPlates() {
  const { scene } = useApp.getState();
  const nonempty = scene?.plates.flatMap(({ instances }, index) => (instances.length ? [index] : [])) ?? [];
  if (nonempty.length > 1) useApp.setState({ allPlatesStats: true });
  await slicePlates(nonempty);
}

/** The plate toolbar's all-plates statistics item: select it and run Slice All (`GLCanvas3D.cpp:10780-10790`). */
export async function openAllPlatesStats() {
  const { scene, plateSlices, plateErrors, allPlatesStats, slice } = useApp.getState();
  if (!scene || slice.status === "slicing") return;
  const state = allPlatesState({
    plates: scene.plates,
    plateSlices,
    plateErrors,
    selected: allPlatesStats,
    slicing: false,
  });
  if (state.state === "failed") return;
  useApp.setState({ allPlatesStats: true });
  await sliceAllPlates();
}
const isTouchDevice = () => navigator.maxTouchPoints > 0 || window.matchMedia("(pointer: coarse)").matches;
const deviceMemoryGb = () => {
  const value = (navigator as Navigator & { deviceMemory?: number }).deviceMemory;
  return typeof value === "number" ? value : undefined;
};

async function slicePlates(indices: number[]) {
  await flushEmbossText();
  const initial = useApp.getState();
  if (
    !initial.file ||
    !initial.scene ||
    initial.printerSelectionPending ||
    initial.slice.status === "slicing" ||
    indices.length === 0
  )
    return;
  if (initial.presetSelection && presetSliceBlocker(initial.presetSelection, initial.scene)) return;
  const engines = sliceEngines(indices.length, {
    cores: navigator.hardwareConcurrency,
    memoryGb: deviceMemoryGb(),
    touch: isTouchDevice(),
  });
  const firstStartedAt = performance.now();
  useApp.setState({
    currentPlate: indices[0],
    slice: { status: "slicing", startedAt: firstStartedAt },
    arrangeError: undefined,
    plateTicksError: undefined,
    exportError: undefined,
    saveError: undefined,
  });
  const opened = stlSessionOpened();
  await opened;
  await filamentPicksCommitted();
  const { file, scene, overrides, processDraft, presetSelection, plater } = useApp.getState();
  if (!file || !scene || (presetSelection && presetSliceBlocker(presetSelection, scene))) {
    useApp.setState({ slice: { status: "idle" } });
    return;
  }
  const superseded = () => {
    const current = useApp.getState();
    return (
      current.file !== file ||
      current.scene !== scene ||
      current.overrides !== overrides ||
      current.engineCrash !== undefined ||
      stlSessionOpened() !== opened ||
      (presetSelection && (current.presetSelection !== presetSelection || current.processDraft !== processDraft))
    );
  };
  if (indices.length > 1 && engines > 1 && plater) {
    const sorted = [...indices].sort((left, right) => left - right);
    const plateIds = sorted.map((index) => scene.plates[index]?.id ?? index + 1);
    const indexByPlate = new Map(plateIds.map((plate, position) => [plate, sorted[position]!]));
    const allowMixTemp = currentPreferences().enableHighLowTempMixedPrinting;
    const projectEdits = async () => {
      const edits = await presetEdits();
      return {
        overrides: await overrideTokens(overrides),
        ...(edits.length ? { preset_edits: edits } : {}),
      };
    };
    let request: SliceAllRequest;
    if (presetSelection) {
      const { profiles, request: options } = await profileSliceRequest(
        scene,
        presetSelection,
        processDraft,
        plateIds[0],
      );
      request = {
        kind: "profiles",
        catalog: await presetCatalog(),
        selection: profiles,
        options: { ...options, render_thumbnails: true },
      };
    } else if (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model") {
      request = { kind: "project", overrides: await overrideTokens(overrides), allowMixTemp };
    } else {
      const scoped = await projectEdits();
      request = {
        kind: "profiles",
        catalog: await presetCatalog(),
        selection: FROM_PROJECT,
        options: {
          seed: 0,
          placement: "none",
          ...scoped,
          render_thumbnails: true,
          allow_mix_temp: allowMixTemp,
        },
      };
    }
    if (superseded()) {
      useApp.setState({ slice: { status: "idle" } });
      return;
    }
    const active = new Set(sorted);
    let shown = sorted[0]!;
    const plateStartedAt = new Map<number, number>();
    const controller = new AbortController();
    const unsubscribe = useApp.subscribe(() => {
      if (superseded()) controller.abort();
    });
    const onStatus = (plate: number, progress: SlicingStatus) => {
      const index = indexByPlate.get(plate);
      if (index === undefined) return;
      if (!plateStartedAt.has(index)) plateStartedAt.set(index, performance.now());
      if (index !== shown) return;
      useApp.setState(({ slice: running }) =>
        running.status === "slicing" && running.startedAt === firstStartedAt && !superseded()
          ? { slice: { ...running, progress } }
          : {},
      );
    };
    const onPlate = (plate: number, answer: SliceResult | Error) => {
      const index = indexByPlate.get(plate);
      if (index === undefined || controller.signal.aborted || superseded()) return;
      const startedAt = plateStartedAt.get(index) ?? firstStartedAt;
      applySliceOutcome(index, answer, performance.now() - startedAt, false);
      active.delete(index);
      if (active.size === 0) return;
      const next = sorted.find((candidate) => active.has(candidate))!;
      if (next !== shown) {
        shown = next;
        useApp.setState({ currentPlate: next, slice: { status: "slicing", startedAt: firstStartedAt } });
      }
    };
    try {
      await sliceAll(plater, plateIds, {
        engines,
        request,
        signal: controller.signal,
        onStatus,
        onPlate,
      });
      if (superseded()) {
        useApp.setState({ slice: { status: "idle" } });
        return;
      }
      const last = sorted[sorted.length - 1]!;
      useApp.setState({ currentPlate: last });
      const state = useApp.getState();
      const lastSlice = state.plateSlices[last];
      const lastError = state.plateErrors[last];
      if (lastError) {
        useApp.setState({ slice: lastError });
      } else if (lastSlice) {
        if (lastSlice.toolpaths) await plater.preview(scene.plates[last]?.id ?? last + 1);
        if (useApp.getState().file !== file) return;
        if (superseded()) {
          useApp.setState({ slice: { status: "idle" } });
          return;
        }
        applySliceOutcome(last, lastSlice, lastSlice.elapsedMs, true);
      }
    } catch (error) {
      if (controller.signal.aborted || superseded()) {
        useApp.setState(({ slice: running }) =>
          running.status === "slicing" && running.startedAt === firstStartedAt ? { slice: { status: "idle" } } : {},
        );
        return;
      }
      if (useApp.getState().file === file) {
        useApp.setState({
          slice: { status: "error", error: error instanceof Error ? error.message : String(error), warnings: [] },
        });
      }
    } finally {
      unsubscribe();
    }
    return;
  }
  for (const [pos, index] of indices.entries()) {
    const startedAt = pos === 0 ? firstStartedAt : performance.now();
    useApp.setState(({ plateErrors }) => {
      const { [index]: _previous, ...rest } = plateErrors;
      return {
        ...(pos > 0 ? { currentPlate: index } : {}),
        slice: { status: "slicing", startedAt },
        arrangeError: undefined,
        plateTicksError: undefined,
        exportFinishedNotice: undefined,
        plateErrors: rest,
      };
    });
    const plate = scene.plates[index]?.id;
    const onStatus = (progress: SlicingStatus) =>
      useApp.setState(({ slice: running }) =>
        running.status === "slicing" && running.startedAt === startedAt && !superseded()
          ? { slice: { ...running, progress } }
          : {},
      );
    try {
      let result: SliceResult;
      const projectEdits = async () => {
        const edits = await presetEdits();
        return {
          overrides: await overrideTokens(overrides),
          ...(edits.length ? { preset_edits: edits } : {}),
        };
      };
      if (presetSelection) {
        result = await sliceWithPresets(file, scene, presetSelection, processDraft, plate, onStatus);
      } else if (file.kind === "stl-batch" || file.kind === "step" || file.kind === "model") {
        result = await plater!.slice(plate, await overrideTokens(overrides), onStatus, {
          allowMixTemp: currentPreferences().enableHighLowTempMixedPrinting,
        });
      } else if (plater) {
        const scoped = await projectEdits();
        result = await plater.sliceWithProfiles(
          await presetCatalog(),
          FROM_PROJECT,
          {
            plate,
            seed: 0,
            placement: "none",
            ...scoped,
            render_thumbnails: true,
            allow_mix_temp: currentPreferences().enableHighLowTempMixedPrinting,
          },
          onStatus,
        );
      } else {
        throw new Error("The project has no plater session.");
      }
      if (useApp.getState().file !== file) return;
      // Plater.cpp:11402-11466: applying a new config invalidates a running slice.
      if (superseded()) {
        useApp.setState({ slice: { status: "idle" } });
        return;
      }
      applySliceOutcome(index, result, performance.now() - startedAt, true);
    } catch (error) {
      if (useApp.getState().file === file) {
        if (superseded()) {
          useApp.setState({ slice: { status: "idle" } });
          return;
        }
        applySliceOutcome(
          index,
          error instanceof Error ? error : new Error(String(error)),
          performance.now() - startedAt,
          true,
        );
        if (error instanceof SliceFailureError) continue;
      }
      return;
    }
  }
}

export { download, exportAllGcode, exportGcode, setSliceResult } from "./gcodeExport";

export {
  moveLayerThumb,
  setPreview,
  stepLayers,
  stepTopLayer,
  toggleGcodeWindow,
  toggleOneLayer,
} from "./previewActions";

/**
 * TabPrinter::on_preset_loaded (Tab.cpp:6509-6521): a printer family change replaces
 * nozzle_volume_type with the app config's stored types for the new base printer, else with
 * the printer's default_nozzle_volume_type.
 */
async function resetProjectNozzleTypes(
  previousBase: string,
  scene: NonNullable<ReturnType<typeof useApp.getState>["scene"]>,
) {
  if (!scene.settings || !previousBase) return;
  const values = { ...scene.settings.project, ...scene.settings.printer };
  const projectPrinter = firstString(values, "printer_settings_id") ?? "";
  if (!projectPrinter) return;
  const projectBase = await printerBaseName(projectPrinter);
  if (previousBase === projectBase) return;
  const stored = storedConfig.nozzleVolumeTypes[projectBase];
  const types = stored?.length ? stored : stringList(values, "default_nozzle_volume_type");
  const current = stringList(scene.settings.project, "nozzle_volume_type");
  if (!types.length || JSON.stringify(types) === JSON.stringify(current)) return;
  setOverride("nozzle_volume_type", types, current);
}

export { resetOverrides, setOverride } from "./overrideEdits";
