import { SliceFailureError } from "@ares-slicer/wasm";
import type { PlaterSession, SliceResult, SlicingStatus } from "@ares-slicer/wasm";
import { readArrangeSettings } from "./arrange";
import { importThreeMf, importMessage, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { importModelFile } from "./modelImport";
import { isThreeMfFile } from "./modelFiles";
import { projectStem } from "./fileNames";
import { resetLayerRangeState, selectObjectState } from "./layerRanges";
import { loadedObjectsSelection } from "./selection";
import { setSelectionMode } from "./selectionMode";
import { setSelectionOrigin } from "./selection";
import { mergeWipeTowerNotices } from "./platesNotices";
import { currentPreferences, setPreference } from "./preferenceActions";
import { askProjectPresetWarning } from "./projectPresetWarning";
import { presetCatalog } from "./presetCatalog";
import * as publishedProject from "./publishedProject";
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
import { projectFilamentState, saveProjectSelection } from "./presetPersistence";
import { overrideTokens, presetEdits, sliceWithPresets } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { beginSessionImport, cancelSessionImports, handOffPreviousSession } from "./importSession";
import { invalidValuesWarning, substitutionDialog } from "./loadText";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { resetProjectNozzleTypes } from "./projectNozzleTypes";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { drawTip } from "./dailyTip";
import { decodeSettings } from "./typedSettings";
import { allPlatesState } from "./allPlatesState";
import { flushEmbossText } from "./embossController";
import { setSliceResult } from "./gcodeExport";
import { showNotice } from "./unsavedChanges";
import { liveValidationFromSlice, liveValidationHasError } from "./liveValidation";
import { type SlicedPlate, useApp } from "./store";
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

/** Loads a 3MF with the chosen strategy (project or geometry) without reading Load behavior again. */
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
    const imported = await importThreeMf(bytes, file.name, strategy);
    const plater = imported.session;
    pending = plater;
    if (!isCurrent()) {
      void plater.free();
      pending = null;
      return;
    }
    const warning = imported?.info.preset_warning;
    if (warning && !currentPreferences().noWarnWhenModifiedGcodes) {
      const dontShow = await askProjectPresetWarning(warning);
      if (!isCurrent()) {
        void plater?.free();
        pending = null;
        return;
      }
      if (dontShow) setPreference({ noWarnWhenModifiedGcodes: true });
    }
    if (plater) await installVendors(plater);
    const [publishedOpen, opened] = await publishedProject.readPublishedOpen(plater);
    const published = Boolean(publishedOpen && opened);
    const loadWarning = publishedProject.publishedNotice(publishedOpen) ?? undefined;
    const selected = plater ? await plater.selectPlate(0) : null;
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }
    const scene = plater
      ? { ...(await plater.scene()), wipeTower: selected!.wipeTower }
      : await slicer.loadScene(bytes, file.name);
    const invalidValues = plater ? invalidValuesWarning(await plater.invalidValues()) : undefined;
    const substitutions = scene.substitutedSettings ?? [];
    const typedSettings = scene.settings && (await decodeSettings(await configDefs, scene.settings));
    const arrange = await readArrangeSettings(plater);
    // A 3MF's config replaces the current presets (Plater.cpp:9514-9515, :9623); a published
    // project keeps the receiver selection and applies its overlay as edits of those presets.
    const projectPresets = imported.info.effective_strategy === "project" && !published;
    const replacedPrinter = projectPresets ? useApp.getState().presetSelection : null;
    const previousPrinterBase = replacedPrinter
      ? (replacedPrinter.printerBase ?? (await printerBaseName(replacedPrinter.printer)))
      : "";
    const publishedFiles =
      publishedOpen && opened ? await publishedProject.preparePublishedImport(opened, imported.externalProfiles) : null;
    if (!isCurrent()) {
      void plater.free();
      pending = null;
      return;
    }
    const previous = useApp.getState().plater;
    const selection = useApp.getState().presetSelection;
    const publishedPatch =
      publishedOpen && opened ? publishedProject.publishedImport(opened, publishedOpen, scene.settings) : null;
    const publishedPending = publishedPatch
      ? {
          keys: publishedPatch.publishedOpen.pending_published_keys,
          material: publishedPatch.publishedOpen.pending_material_keys,
          legacy: publishedPatch.publishedOpen.pending_legacy_process,
        }
      : null;
    const appliedPresetImports =
      publishedPatch && publishedFiles ? publishedProject.applyPublishedPresetFiles(publishedFiles) : null;
    const geometry = imported?.info.effective_strategy === "geometry";
    // Plater.cpp:9451–9622 only loads the project presets and project config when config was loaded; any other file
    // adds its model only (Model::read_from_file, Plater.cpp:9835), so the selection keeps its palette and flush data.
    useApp.setState({
      presetSelection: publishedPatch?.presetSelection ?? (projectPresets ? null : selection),
      ...(publishedPatch
        ? { ...publishedPatch, publishedPending }
        : {
            publishedOpen: geometry ? useApp.getState().publishedOpen : null,
            publishedPending: geometry && useApp.getState().publishedOpen ? useApp.getState().publishedPending : null,
            ...(projectPresets
              ? { compatible: null, printerPanel: null, processDraft: {}, printerDraft: {}, filamentDrafts: {} }
              : {}),
          }),
      ...(appliedPresetImports ? { presetImports: appliedPresetImports } : {}),
      file: { kind: "single", name: file.name, bytes },
      scene,
      sessionSettings: scene.settings ?? null,
      plater,
      currentPlate: 0,
      arrange,
      importMessage: importMessage(imported.info),
      arrangeError: undefined,
      plateTicksError: undefined,
      plateImex: null,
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
      loadWarning,
      invalidValues,
      plateInfoNotice: undefined,
      exportFinishedNotice: undefined,
      wipeTowerNotices: mergeWipeTowerNotices([], selected?.wipeTowerNotices ?? []),
      ...(selected?.spiralVaseNotices?.length ? { spiralVasePrompt: selected.spiralVaseNotices } : {}),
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
    // A model file keeps the selection, and its filament count can add slots.
    if (projectPresets) {
      publishedProject.clearProjectImportFiles();
      if (scene.settings) saveProjectSelection(scene.settings);
      await selectPrinter(null);
      if (isCurrent()) await resetProjectNozzleTypes(previousPrinterBase, scene);
    } else if (published && opened) {
      await publishedProject.finishPublishedImport(plater, scene);
    } else if (!geometry && selection) await updateCompatible();
    else if (!selection) {
      await updatePrinterPanel();
      // Without a selection the open loads the project's own printer.
      if (isCurrent()) await seedNozzleCount();
    }
    if (isCurrent() && strategy === 30) {
      if (published) useApp.setState({ projectName: "Untitled", projectFile: null });
      else useApp.setState({ projectFile: projectStem(file.name, "Untitled") });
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
 * selected presets, their edits and the project's palette and flush data stay. A selection without its
 * own filamentProject takes the opened project's config from the scene before the scene goes away.
 */
export async function newProject() {
  cancelSessionImports();
  await filamentPicksCommitted();
  publishedProject.clearProjectImportFiles();
  const { plater, presetSelection: selection, scene } = useApp.getState();
  const savedProject =
    selection && !selection.filamentProject ? projectFilamentState(scene?.settings ?? null) : undefined;
  useApp.setState({
    ...(selection ? { presetSelection: selection } : { compatible: null, printerPanel: null }),
    file: null,
    scene: null,
    sessionSettings: null,
    plater: null,
    loadingFile: false,
    currentPlate: 0,
    arrange: null,
    arrangeError: undefined,
    plateTicksError: undefined,
    plateImex: null,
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
    publishedOpen: null,
    publishedPending: null,
    fixModelNotices: [],
    objectInfoLoad: null,
  });
  void plater?.free();
  if (selection) await updateCompatible(savedProject);
}
export function selectObject(id: number | null) {
  setSelectionOrigin("canvas");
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
  const firstStartedAt = performance.now();
  // on_slicing_began (Plater.cpp:13320) draws a tip and closes its window.
  drawTip();
  useApp.setState({
    dailyTipsOpen: false,
    currentPlate: indices[0],
    slice: { status: "slicing", startedAt: firstStartedAt },
    arrangeError: undefined,
    plateTicksError: undefined,
    exportError: undefined,
    saveError: undefined,
  });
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
      current.overrides !== overrides ||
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
        exportFinishedNotice: undefined,
        plateErrors: rest,
      };
    });
    const plate = scene.plates[index]?.id;
    // The per-layer statuses arrive in bursts: each frame shows the latest, as the original stores the status and
    // schedules a frame (`NotificationManager::set_slicing_progress_percentage`, `NotificationManager.cpp:2915-2925`).
    let latest: SlicingStatus | undefined;
    const showLatest = () => {
      const progress = latest;
      latest = undefined;
      useApp.setState(({ slice: running }) =>
        running.status === "slicing" && running.startedAt === startedAt && !superseded()
          ? { slice: { ...running, progress } }
          : {},
      );
    };
    const onStatus = (status: SlicingStatus) => {
      if (!latest) requestAnimationFrame(showLatest);
      latest = status;
    };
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
export { download, exportAllGcode, exportGcode, setSliceResult } from "./gcodeExport";

export {
  moveLayerThumb,
  setPreview,
  stepLayers,
  stepTopLayer,
  toggleGcodeWindow,
  toggleOneLayer,
} from "./previewActions";

export { resetOverrides, setOverride } from "./overrideEdits";
