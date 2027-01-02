import type { PlaterSession, ProjectSettings } from "@ares-slicer/wasm";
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
import { storedConfig } from "./persistence";
import { setOverride } from "./overrideEdits";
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
import { projectFilamentState, saveProjectSelection, withoutProject } from "./presetPersistence";
import { beginSessionImport, cancelSessionImports, handOffPreviousSession } from "./importSession";
import { invalidValuesWarning, substitutionDialog } from "./loadText";
import { seedNozzleCount } from "./nozzleCount";
import { updatePrinterPanel } from "./printer";
import { slicer } from "./slicer";
import { recoverSession } from "./engineRecovery";
import { ensureEmptyProject } from "./emptyProject";
import { decodeSettings } from "./typedSettings";
import { showToolError } from "./toolError";
import { showNotice } from "./unsavedChanges";
import { type PresetSelection, useApp } from "./store";
import { filamentNames, firstString, stringList } from "../sidebar/options";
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
    async () => {
      await ensureEmptyProject().catch(showToolError);
      markProjectClean();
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

function printerInstalled(model: string, variant: string): boolean {
  return Object.values(useApp.getState().installedPrinters).some((models) => models[model]?.includes(variant));
}

/** The project's embedded preset names, kept when New Project starts from a project-preset selection. */
function projectPresetSelection(settings: ProjectSettings | null): PresetSelection | null {
  const printer =
    firstString(settings?.printer, "printer_settings_id") ?? firstString(settings?.project, "printer_settings_id");
  const process =
    firstString(settings?.process, "print_settings_id") ?? firstString(settings?.project, "print_settings_id");
  const filaments = filamentNames(settings);
  if (!printer || !process || filaments.length === 0 || filaments.some((filament) => !filament)) return null;
  const { systemPrinters } = useApp.getState();
  if (
    !systemPrinters.some((item) => item.name === printer && printerInstalled(item.printer_model, item.printer_variant))
  )
    return null;
  return { printer, process, filaments };
}

/** The stored selection of the first installed printer, after a project-preset selection clears the store. */
function storedPrinterSelection(): PresetSelection | null {
  const { systemPrinters, installedPrinters } = useApp.getState();
  const installed = (model: string, variant: string) =>
    Object.values(installedPrinters).some((models) => models[model]?.includes(variant));
  const printer = systemPrinters.find((item) => {
    const saved = storedConfig.printers[item.name];
    return installed(item.printer_model, item.printer_variant) && !!saved?.process && saved.filaments.length > 0;
  });
  if (!printer) return null;
  const saved = storedConfig.printers[printer.name]!;
  return { printer: printer.name, process: saved.process!, filaments: saved.filaments, bedType: saved.bedType };
}

/**
 * Plater::new_project (Plater.cpp:16064) with the Keep answer: the model, its plates and slices go, the
 * selected presets and their edits stay. An opened 3MF's own presets go with its scene.
 */
export async function newProject() {
  cancelSessionImports();
  await filamentPicksCommitted();
  const { plater, presetSelection: selection, scene } = useApp.getState();
  const usable = (candidate: PresetSelection | null | undefined): candidate is PresetSelection =>
    Boolean(candidate?.process && candidate.filaments.length > 0 && candidate.filaments.every(Boolean));
  const nextSelection = usable(selection)
    ? selection
    : (projectPresetSelection(scene?.settings ?? null) ?? storedPrinterSelection());
  const savedProject =
    nextSelection && !nextSelection.filamentProject ? projectFilamentState(scene?.settings ?? null) : undefined;
  useApp.setState({
    ...(nextSelection ? { presetSelection: nextSelection } : { compatible: null, printerPanel: null }),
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
  if (nextSelection) await updateCompatible(savedProject);
  await ensureEmptyProject(nextSelection);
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
