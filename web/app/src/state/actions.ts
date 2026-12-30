import { SliceFailureError } from "@ares-slicer/wasm";
import type { PlaterSession, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { loadArrangeSettings, readArrangeSettings } from "./arrange";
import { importThreeMf, importMessage, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { importModelFile } from "./modelImport";
import { isNamedModelFile, isStepFile, isThreeMfFile } from "./modelFiles";
import { projectStem } from "./fileNames";
import { resetLayerRangeState, selectObjectState } from "./layerRanges";
import { setSelectionMode } from "./selectionMode";
import { currentPreferences, threeMfLoadAction } from "./preferenceActions";
import { storedConfig } from "./persistence";
import { setOverride } from "./overrideEdits";
import { presetCatalog } from "./presetCatalog";
import { addRecentProject, recentError } from "./recentFiles";
import { withUnsavedProjectConfirm } from "./projectClose";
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
import { overrideTokens, presetEdits, sliceWithPresets } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { stlSessionOpened } from "./stlSession";
import {
  beginSessionImport,
  cancelSessionImports,
  handOffPreviousSession,
  invalidValuesWarning,
  substitutionsWarning,
} from "./importSession";
import { openStepFile } from "./stepImport";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { decodeSettings } from "./typedSettings";
import { allPlatesState } from "./allPlatesState";
import { setSliceResult } from "./gcodeExport";
import { liveValidationFromSlice, liveValidationHasError } from "./liveValidation";
import { type SlicedPlate, useApp } from "./store";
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

const LOAD_GEOMETRY_ONLY = 4;
const OPEN_AS_PROJECT = 30;

/** Opens a 3MF by Load behavior (Plater.cpp:18977-19040): asks or imports with the decided strategy. */
export function openThreeMf(file: File, importing: boolean) {
  const action = threeMfLoadAction(importing);
  if (action === "ask") {
    useApp.setState({ loadingFile: false, pendingImportFile: file });
    return;
  }
  if (action === "geometry") void importFile(file, LOAD_GEOMETRY_ONLY);
  else void withUnsavedProjectConfirm(() => importFile(file, OPEN_AS_PROJECT));
}

let stlImports = 0;

function dispatchModelFiles(files: File[]) {
  if (files.length === 1) {
    const file = files[0];
    if (isStepFile(file.name)) {
      useApp.setState({ loadingFile: false });
      void openStepFile(file);
    } else if (isThreeMfFile(file.name)) {
      openThreeMf(file, true);
    } else if (isNamedModelFile(file.name)) void importFile(file);
    else void importModelFile(file);
  } else if (files.every((file) => isNamedModelFile(file.name)))
    useApp.setState({ loadingFile: false, stlImport: { id: ++stlImports, files }, loadError: undefined });
  else useApp.setState({ loadingFile: false, loadError: "multiple inputs must all be model files" });
}

/** Shared picker/drop entry (`Plater::add_model`, Plater.cpp:16670–16692), with lazy OpenSCAD transpile. */
export function importPathFiles(items: readonly { path: string; file: File }[]) {
  if (!items.length) return;
  if (!items.some(({ path }) => /\.(scad|zip)$/i.test(path))) return dispatchModelFiles(items.map((i) => i.file));
  useApp.setState({
    loadingFile: true,
    loadError: undefined,
    loadWarning: undefined,
    saveError: undefined,
    exportError: undefined,
  });
  void import("./scadImport")
    .then(({ resolveScadProjectInputs }) => resolveScadProjectInputs(items))
    .then(dispatchModelFiles, (error: Error) => useApp.setState({ loadingFile: false, loadError: error.message }));
}

export const importFiles = (files: File[]) =>
  importPathFiles(files.map((file) => ({ path: file.webkitRelativePath || file.name, file })));

/**
 * Applies a picked 3MF strategy from `ThreeMfImportDialog`; `importFile` itself is the strategy choice and does
 * not re-read Load behavior.
 */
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
    const loadWarning =
      [substitutionsWarning(scene.substitutedSettings), plater && invalidValuesWarning(await plater.invalidValues())]
        .filter(Boolean)
        .join("\n\n") || undefined;
    const typedSettings = scene.settings && (await decodeSettings(await configDefs, scene.settings));
    const arrange = plater ? await readArrangeSettings(plater) : null;
    // A 3MF's config replaces the current presets (Plater.cpp:9514-9515, :9623).
    const projectPresets = imported?.info.effective_strategy === "project";
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }
    const previous = useApp.getState().plater;
    const selection = useApp.getState().presetSelection;
    const previousPrinterBase = selection?.printerBase ?? (selection ? await printerBaseName(selection.printer) : "");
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
          ? { ...selection, filamentProject: undefined }
          : selection,
      ...(projectPresets
        ? { compatible: null, printerPanel: null, processDraft: {}, printerDraft: {}, filamentDrafts: {} }
        : {}),
      file: { kind: "single", name: file.name, bytes },
      scene,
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
      selectedObject: null,
      selectedInstance: null,
      filamentSelection: [],
      ...resetLayerRangeState,
      optionJump: null,
      overrides: geometry ? useApp.getState().overrides : {},
      slice: { status: "idle" },
      loadWarning,
      wipeTowerNotices: [],
      fixModelNotices: [],
      objectInfoLoad: scene?.objects[0]?.id ?? null,
    });
    pending = null;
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
    ...(selection
      ? { presetSelection: { ...selection, filamentProject: undefined } }
      : { compatible: null, printerPanel: null }),
    file: null,
    scene: null,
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
    fixModelNotices: [],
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
async function slicePlates(indices: number[]) {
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
  const { file, scene, overrides, processDraft, presetSelection, plater } = useApp.getState();
  if (!file || !scene || (presetSelection && presetSliceBlocker(presetSelection, scene))) {
    useApp.setState({ slice: { status: "idle" } });
    return;
  }
  const superseded = () => {
    const current = useApp.getState();
    return (
      current.file !== file ||
      current.overrides !== overrides ||
      stlSessionOpened() !== opened ||
      (presetSelection && (current.presetSelection !== presetSelection || current.processDraft !== processDraft))
    );
  };
  for (const [pos, index] of indices.entries()) {
    const startedAt = pos === 0 ? firstStartedAt : performance.now();
    useApp.setState(({ plateErrors }) => {
      const { [index]: _previous, ...rest } = plateErrors;
      return {
        ...(pos > 0 ? { currentPlate: index } : {}),
        slice: { status: "slicing", startedAt },
        arrangeError: undefined,
        plateTicksError: undefined,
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
        result = await slicer.sliceStl(file.bytes);
      }
      if (useApp.getState().file !== file) return;
      // Plater.cpp:11402-11466: applying a new config invalidates a running slice.
      if (superseded()) {
        useApp.setState({ slice: { status: "idle" } });
        return;
      }
      setSliceResult(result, performance.now() - startedAt);
      useApp.setState(({ plateSlices, slice: done }) => ({
        plateSlices: { ...plateSlices, [index]: done as SlicedPlate },
        liveValidation: liveValidationFromSlice({ plate: index, warnings: result.warnings }),
      }));
    } catch (error) {
      if (useApp.getState().file === file) {
        if (superseded()) {
          useApp.setState({ slice: { status: "idle" } });
          return;
        }
        const failure = error instanceof SliceFailureError ? error : undefined;
        const failed = {
          status: "error" as const,
          error: (error as Error).message,
          warnings: failure?.warnings ?? [],
          ...(failure?.target === undefined ? {} : { target: failure.target }),
          ...(failure?.validation ? { validation: true } : {}),
        };
        useApp.setState(({ plateErrors }) => {
          const next = liveValidationFromSlice({
            plate: index,
            warnings: failure?.warnings ?? [],
            ...(failure === undefined ? {} : { failure }),
          });
          return {
            slice: failed,
            plateErrors: { ...plateErrors, [index]: failed },
            ...(next === undefined ? {} : { liveValidation: next }),
          };
        });
      }
      return;
    }
  }
}
export { download, exportAllGcode, exportGcode, gcodeFileName, setSliceResult } from "./gcodeExport";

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
