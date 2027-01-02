import type { PlaterSession } from "@ares-slicer/wasm";
import { readArrangeSettings } from "./arrange";
import { importThreeMf, importMessage, GEOMETRY_PRESETS_REQUIRED } from "./threeMfImport";
import { importModelFile } from "./modelImport";
import { isThreeMfFile } from "./modelFiles";
import { projectStem } from "./fileNames";
import { resetLayerRangeState, selectObjectState } from "./layerRanges";
import { loadedObjectsSelection } from "./selection";
import { setSelectionMode } from "./selectionMode";
import { mergeWipeTowerNotices } from "./platesNotices";
import { currentPreferences, setPreference } from "./preferenceActions";
import { askProjectPresetWarning } from "./projectPresetWarning";
import * as publishedProject from "./publishedProject";
import { addRecentProject, recentError } from "./recentFiles";
import { markProjectClean } from "./projectDirty";
import {
  filamentPicksCommitted,
  installVendors,
  printerBaseName,
  selectPrinter,
  sessionRestored,
  updateCompatible,
} from "./presets";
import { saveProjectSelection, withoutProject } from "./presetPersistence";
import { beginSessionImport, cancelSessionImports, handOffPreviousSession } from "./importSession";
import { invalidValuesWarning, substitutionDialog } from "./loadText";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { resetProjectNozzleTypes } from "./projectNozzleTypes";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { decodeSettings } from "./typedSettings";
import { useApp } from "./store";
import { showNotice } from "./unsavedChanges";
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
    const imported = /\.3mf$/i.test(file.name) ? await importThreeMf(bytes, file.name, strategy) : null;
    const plater = imported?.session ?? null;
    pending = plater;
    if (!isCurrent()) {
      void plater?.free();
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
    const selected = plater ? await plater.selectPlate(0) : null;
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }
    const scene = plater
      ? { ...(await plater.scene()), wipeTower: selected!.wipeTower }
      : await slicer.loadScene(bytes, file.name);
    const [publishedOpen, opened] = await publishedProject.readPublishedOpen(plater);
    const published = Boolean(publishedOpen && opened);
    const project = imported?.info.effective_strategy === "project";
    const geometry = imported?.info.effective_strategy === "geometry";
    const openedProject = Boolean(opened && !published && project);
    const invalidValues = plater ? invalidValuesWarning(await plater.invalidValues()) : undefined;
    const substitutions = scene.substitutedSettings ?? [];
    const typedSettings = scene.settings && (await decodeSettings(await configDefs, scene.settings));
    const arrange = plater ? await readArrangeSettings(plater) : null;
    // A 3MF's config replaces the current presets (Plater.cpp:9514-9515, :9623); a published
    // project keeps the receiver selection and applies its overlay as edits of those presets.
    const projectPresets = project && !opened;
    const replacedPrinter = openedProject || projectPresets ? useApp.getState().presetSelection : null;
    const previousPrinterBase = replacedPrinter
      ? (replacedPrinter.printerBase ?? (await printerBaseName(replacedPrinter.printer)))
      : "";
    const publishedFiles =
      opened && !geometry
        ? await publishedProject.preparePublishedImport(opened, imported?.externalProfiles ?? [])
        : null;
    if (!isCurrent()) {
      void plater?.free();
      pending = null;
      return;
    }

    const previous = useApp.getState().plater;
    const selection = useApp.getState().presetSelection;
    const publishedPatch =
      opened && !geometry ? publishedProject.publishedImport(opened, publishedOpen, scene.settings, published) : null;
    const appliedPresetImports =
      publishedPatch && publishedFiles ? publishedProject.applyPublishedPresetFiles(publishedFiles) : null;
    // The import replaces the scene; a replaced 3MF's project config, and the palette and flush data the selection
    // took from it, go with that scene as on New project (newProject below).
    const replacesProject = Boolean(useApp.getState().scene?.settings);
    // Plater.cpp:9451–9622 only loads the project presets and project config when config was loaded; any other file
    // adds its model only (Model::read_from_file, Plater.cpp:9835), so the selection keeps its palette and flush data.
    useApp.setState({
      presetSelection:
        publishedPatch?.presetSelection ??
        (projectPresets ? null : selection && replacesProject && !geometry ? withoutProject(selection) : selection),
      ...(publishedPatch ?? {
        publishedOpen: geometry ? useApp.getState().publishedOpen : null,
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
      loadWarning: publishedProject.publishedNotice(publishedOpen) || undefined,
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
    await handOffPreviousSession(plater, previous, Boolean(selection && (!project || published)));
    if (!isCurrent()) return;
    // A model file keeps the selection, and its filament count can add slots.
    if (projectPresets) {
      publishedProject.clearProjectImportFiles();
      if (scene.settings) saveProjectSelection(scene.settings);
      await selectPrinter(null);
      if (isCurrent()) await resetProjectNozzleTypes(previousPrinterBase, scene);
    } else if (opened && !geometry && plater) {
      await publishedProject.finishPublishedImport(plater, scene, openedProject);
      if (openedProject && isCurrent()) await resetProjectNozzleTypes(previousPrinterBase, scene);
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
 * selected presets and their edits stay. An opened 3MF's own presets go with its scene.
 */
export async function newProject() {
  cancelSessionImports();
  await filamentPicksCommitted();
  publishedProject.clearProjectImportFiles();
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
    publishedOpen: null,
    publishedEdit: null,
    objectInfoLoad: null,
  });
  void plater?.free();
  if (selection) await updateCompatible();
}
export function selectObject(id: number | null) {
  setSelectionMode("instance");
  useApp.setState(selectObjectState(id));
}
export { openAllPlatesStats, sliceAllPlates, slicePlate } from "./slicePlates";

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
