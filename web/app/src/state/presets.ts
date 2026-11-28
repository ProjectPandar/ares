import type { CurrentPrinter, FilamentSlotState } from "@ares-slicer/wasm";
import { firstString } from "../sidebar/options";
import { selectionExtruders } from "./extruders";
import {
  deleteImport,
  loadImports,
  type PrinterSettings,
  saveConfig,
  saveImports,
  storedConfig,
  storedConfigExists,
} from "./persistence";
import {
  addImportFiles,
  collidingSavedProcess,
  importedNames,
  presetCatalog,
  publishProcess,
  restoreSavedProcesses,
  startupPresetCatalog,
  updateInstalledFilaments,
  updateSystemPrinters,
  warmProjectPresetBundle,
} from "./presetCatalog";
import { projectFilamentState, rememberedSelection, saveSelection } from "./presetPersistence";
import { overrideTokens } from "./presetSlice";
import { printerBedType, updatePrinterPanel } from "./printer";
import { mayReplaceProcess } from "./processDraft";
import { slicer } from "./slicer";
import { invalidatedSlices, type PresetSelection, useApp } from "./store";

export { FILAMENT_LIBRARY } from "./projectPresets";
export {
  dialogFilaments,
  importedNames,
  installVendors,
  presetCatalog,
  setInstalledFilaments,
  updateInstalledFilaments,
  updateSystemPrinters,
} from "./presetCatalog";
export { exportedProject, presetSliceBlocker, projectFilamentState, saveSelection } from "./presetPersistence";

/**
 * GUI_App startup (PresetBundle::load_selections, PresetBundle.cpp:2723): the stored
 * imports join the catalog and the stored printer is selected again.
 */
async function restoreSession() {
  const stored = await loadImports();
  for (const { key, file } of stored) {
    try {
      const parsed = await slicer.parsePresetBundle(file.bytes, file.filename);
      addImportFiles([{ input: file.bytes, filename: file.filename }]);
      useApp.setState(({ presetImports }) => ({ presetImports: [...presetImports, parsed] }));
    } catch {
      await deleteImport(key);
    }
  }
  await restoreSavedProcesses();
  const catalog = await startupPresetCatalog();
  const [printers] = await Promise.all([updateSystemPrinters(catalog), updateInstalledFilaments()]);
  // GUI_App::config_wizard_startup (GUI_App.cpp:10129-10135): no app config, or only default
  // printers (Preset.cpp:4599-4606), where imported printers count as visible.
  const { systemPrinters, presetImports } = useApp.getState();
  if (!storedConfigExists || (systemPrinters.length === 0 && importedNames(presetImports, "machine").size === 0)) {
    useApp.setState({ wizard: "first-run" });
  }
  const { printer } = storedConfig;
  // select_preset_by_name_strict: use the already loaded printer list, including user presets.
  if (printer !== null && printers) {
    if (printers.some(({ name }) => name === printer)) await selectPrinter(printer);
    else saveConfig({ printer: null });
  }
  await warmProjectPresetBundle();
}

/** The startup selection; a file load waits for it, as the plater only takes files after GUI_App init. */
export const sessionRestored = restoreSession();

/** Whether the selection still has the printer and process a filter ran for; filaments do not change it. */
function filtered({ printer, process }: PresetSelection) {
  const selection = useApp.getState().presetSelection;
  return selection?.printer === printer && selection.process === process;
}

/**
 * PresetBundle::update_compatible(Always) for the selected printer and process: the compatible
 * lists, and each missing or incompatible filament slot replaced by the best compatible visible
 * preset (PresetBundle.cpp:8650-8673), then the slots padded to the printer's minimum
 * (update_multi_material_filament_presets, 8611-8617). `project` replaces the selection's palette and flush data.
 */
export async function updateCompatible(project?: Partial<FilamentSlotState>, stillSelected = () => true) {
  const selection = useApp.getState().presetSelection;
  if (!selection) {
    useApp.setState({ compatible: null });
    return;
  }
  useApp.setState({ compatible: { status: "filtering" } });
  try {
    const catalog = await presetCatalog();
    const start = performance.now();
    const presets = await catalog
      .filterCompatible(selection.printer, selection.process)
      .finally(() => performance.measure("ares:filter-compatible-presets", { start }));
    // PresetComboBoxes.cpp:1216-1226: each filament's type and vendor for the combo's grouping.
    const values = await catalog.presetValues("filament", presets.filaments, ["filament_type", "filament_vendor"]);
    const filamentInfo = new Map(
      presets.filaments.map((name, index) => [
        name,
        {
          type: firstString(values[index], "filament_type") ?? "",
          vendor: firstString(values[index], "filament_vendor") ?? "",
        },
      ]),
    );
    const { scene, installedFilaments } = useApp.getState();
    const selected = await catalog.selectCompatibleFilaments(
      selection.printer,
      selection.process,
      selection.filaments,
      [...installedFilaments],
    );
    const { filaments, ...filamentProject } = await catalog.normalizeFilamentSlots(selection.printer, {
      ...(project ?? selection.filamentProject ?? projectFilamentState(scene?.settings ?? null)),
      filaments: selected,
    });
    // No project open: load_selections copies the filament colours into filament_multi_colour (PresetBundle.cpp:4116-4117).
    if (!project && !selection.filamentProject && !scene?.settings)
      filamentProject.filament_multi_colour = filamentProject.filament_colour;
    if (stillSelected() && filtered(selection)) {
      const current = useApp.getState().presetSelection!;
      useApp.setState({
        presetSelection: { ...current, filaments, filamentProject },
        compatible: { status: "done", presets, filamentInfo },
      });
    }
  } catch (error) {
    if (stillSelected() && filtered(selection)) {
      useApp.setState({ compatible: { status: "error", error: (error as Error).message } });
    }
  }
}

/** MainFrame::load_config_file: adds the files' presets as user presets. */
export async function importPresetFiles(files: File[]) {
  try {
    const inputs = await Promise.all(files.map(async (file) => new Uint8Array(await file.arrayBuffer())));
    const parsed = await Promise.all(files.map((file, index) => slicer.parsePresetBundle(inputs[index], file.name)));
    const collision = collidingSavedProcess(parsed);
    if (collision !== undefined) throw new Error(`Import conflicts with saved Process preset "${collision}".`);
    addImportFiles(files.map((file, index) => ({ input: inputs[index], filename: file.name })));
    useApp.setState(({ presetImports }) => ({ presetImports: [...presetImports, ...parsed], loadError: undefined }));
    await saveImports(files.map((file, index) => ({ filename: file.name, bytes: inputs[index] })));
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
    return;
  }
  await updateCompatible();
}

let printerSelectionRequest = 0;
let acceptedPrinterSelection = 0;

/**
 * Selects a user or system printer with the selection `remembered` for it (`rememberedSelection`), by default its
 * own; `null` returns to the project's presets. update_compatible(Always) keeps the remembered print while compatible, else picks the one
 * PreferedPrintProfileMatch prefers against the printer's default_print_profile (PresetBundle.cpp:8837-8838).
 */
export function selectPrinter(printer: string | null, stored?: PrinterSettings) {
  return requestPrinterSelection(() => printer, stored);
}

async function requestPrinterSelection(resolve: () => string | null | Promise<string>, stored?: PrinterSettings) {
  const request = ++printerSelectionRequest;
  const { file, presetSelection: previous } = useApp.getState();
  const isLatest = () => request === printerSelectionRequest;
  const stillChoosing = () => {
    const { file: currentFile, presetSelection } = useApp.getState();
    return (
      isLatest() &&
      currentFile === file &&
      presetSelection?.printer === previous?.printer &&
      presetSelection?.process === previous?.process
    );
  };
  // Show filtering in the selection event without replacing the previous compatibility result.
  useApp.setState({ printerSelectionPending: true });
  let stillRelevant = stillChoosing;
  try {
    const printer = await resolve();
    if (!stillChoosing()) return;
    const saved = printer === null ? undefined : storedConfig.printers[printer];
    const remembered = printer === null ? null : rememberedSelection(stored ?? saved);
    const process =
      printer && remembered
        ? ((await (await presetCatalog()).compatiblePrint(printer, remembered.process).catch(() => null)) ?? undefined)
        : undefined;
    if (!stillChoosing() || !(await mayReplaceProcess(process)) || !stillChoosing()) return;

    acceptedPrinterSelection = request;
    // A later choice can be cancelled without replacing the accepted selection.
    const stillSelected = () => {
      const { file: currentFile, presetSelection } = useApp.getState();
      return (
        acceptedPrinterSelection === request && currentFile === file && (presetSelection?.printer ?? null) === printer
      );
    };
    stillRelevant = stillSelected;
    await applyPrinterSelection(printer, process, remembered, saved?.bedType, stillSelected);
  } catch (error) {
    if (stillRelevant()) useApp.setState({ compatible: { status: "error", error: (error as Error).message } });
  } finally {
    if (isLatest()) useApp.setState({ printerSelectionPending: false });
  }
}

async function applyPrinterSelection(
  printer: string | null,
  process: string | undefined,
  remembered: ReturnType<typeof rememberedSelection> | null,
  bedType: string | undefined,
  stillSelected: () => boolean,
) {
  useApp.setState(({ presetSelection, slice }) => ({
    presetSelection: printer && remembered ? { printer, process, filaments: remembered.filaments } : null,
    compatible: printer && remembered ? { status: "filtering" } : null,
    ...(presetSelection?.process === process ? {} : { processDraft: {} }),
    ...invalidatedSlices(slice),
  }));
  // Keep filtering visible until the selected printer has its effective plate type.
  await updatePrinterPanel(stillSelected);
  const { presetSelection: selection, printerPanel } = useApp.getState();
  if (!stillSelected()) return;
  if (selection) {
    useApp.setState({
      presetSelection: {
        ...selection,
        bedType: printerBedType(bedType),
        ...selectionExtruders(selection.printer, printerPanel),
      },
    });
    await updateCompatible(remembered?.project, stillSelected);
  }
  if (stillSelected()) saveSelection();
}

/**
 * Selects the printer a printer model item stands for, resolved from the `current` printer
 * (Plater::priv::on_select_preset, Plater.cpp:9565-9572).
 */
export function selectPrinterModel(model: string, current: CurrentPrinter, variant = "") {
  // Plater::priv::on_select_preset resolves the model and selects its preset in the selection event (Plater.cpp:13016-13031).
  return requestPrinterSelection(async () => {
    const printer = await (await presetCatalog()).similarPrinterPreset(model, variant, current);
    if (printer === null) {
      throw new Error(
        variant ? "Configuration incompatible" : `No printer preset of model "${model}" for "${current.name}"`,
      );
    }
    return printer;
  });
}

/** Selects a process of the compatible list; filaments are filtered against it. */
export async function selectProcess(process: string) {
  if (useApp.getState().presetSelection?.process === process || !(await mayReplaceProcess(process))) return;
  await activateProcess(process);
}

async function activateProcess(process: string, remember = true) {
  const { presetSelection, slice } = useApp.getState();
  if (!presetSelection) return;
  useApp.setState({ presetSelection: { ...presetSelection, process }, processDraft: {}, ...invalidatedSlices(slice) });
  await updateCompatible();
  if (remember && useApp.getState().presetSelection?.process === process) saveSelection();
}

export async function saveProcessAs(source: string, name: string) {
  const { presetSelection, processDraft, vendors } = useApp.getState();
  const current = () => {
    const state = useApp.getState();
    return (
      presetSelection?.process === source &&
      state.presetSelection?.process === source &&
      state.presetSelection.printer === presetSelection.printer &&
      state.vendors === vendors &&
      state.processDraft === processDraft
    );
  };
  await publishProcess(source, name, await overrideTokens(processDraft), () => {
    if (!current()) throw new Error("The process selection or edits changed. Try again.");
    saveSelection({ ...useApp.getState().presetSelection!, process: name });
  });
  if (current()) await activateProcess(name, false);
}

export function selectFilament(slot: number, filament: string) {
  const selection: PresetSelection = useApp.getState().presetSelection!;
  const filaments = [...selection.filaments];
  filaments[slot] = filament;
  useApp.setState({ presetSelection: { ...selection, filaments } });
  saveSelection();
}

/**
 * Why the plate cannot be sliced with the selected presets, or null. An STL
 * is placed by arrange before a preset slice (the CLI's `--arrange`), which
 * is not ported yet.
 */
export function presetSliceBlocker(selection: PresetSelection, scene: Scene): string | null {
  // An STL is centered like one model loaded on an empty plate (Plater.cpp:7149-7160); with more
  // objects OrcaSlicer looks for empty cells instead, which is not ported yet.
  if (scene.format === "stl" && scene.objects.length !== 1) {
    return "Placing more than one STL object on the plate needs arrange, which is not ported yet";
  }
  if (!selection.process) return "Select a process preset to slice";
  if (Array.from({ length: presetFilamentSlots(scene.settings) }).some((_, slot) => !selection.filaments[slot])) {
    return "Select a filament preset for every filament to slice";
  }
  return null;
}

/** Installed vendors and imported presets of the engine catalog. */
export type CatalogSources = { vendors: readonly string[]; presetImports: readonly ParsedPresetBundle[] };

/** The `sliceWithProfiles` / `profileSettings` arguments of a complete selection. */
export async function profileRequest(
  scene: Scene,
  { printer, process, filaments }: PresetSelection,
  { vendors, presetImports }: CatalogSources,
  plate = scene.plates[0]?.id,
) {
  const { loadVendor } = await import("@ares-slicer/profiles");
  const loaded = await Promise.all([FILAMENT_LIBRARY, ...vendors].map(loadVendor));
  const catalog = JSON.stringify({ vendors: loaded, imports: presetImports });
  const options: ProfileSliceOptions = {
    plate,
    seed: 0,
    placement: scene.format === "stl" ? "center" : "none",
  };
  return { catalog, selection: { machine: printer, process: process!, filaments }, options };
}

/**
 * Sidebar edits as engine override tokens: text edits already hold the option's
 * `serialize()` text (the Field.cpp commit), typed values are encoded by the engine.
 */
export async function overrideTokens(overrides: ConfigOverrides): Promise<Record<string, string | string[]>> {
  const isText = (value: OptionValue): value is string | string[] =>
    typeof value === "string" || (Array.isArray(value) && value.every((element) => typeof element === "string"));
  const edits = Object.entries(overrides);
  const typed = edits.filter(([, value]) => !isText(value));
  const encoded = await slicer.encodeConfigValues(typed);
  return Object.fromEntries([
    ...edits.filter((edit): edit is [string, string | string[]] => isText(edit[1])),
    ...typed.map(([key], at) => [key, encoded[at]]),
  ]);
}

/**
 * Slices with the selected presets, like the OrcaSlicer CLI's `--load-settings` /
 * `--load-filaments`: plate `plate` of the edited 3MF over its project config, or an STL centered on
 * the bed as Plater::priv::load_model_objects places a model loaded on an empty
 * plate (Plater.cpp:7056-7058, 7111-7112, 7149-7160). Sidebar edits apply after
 * the presets, as an edit of the selected preset in a settings tab does.
 */
export async function sliceWithPresets(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  overrides: ConfigOverrides,
  plate?: number,
): Promise<SliceResult> {
  const { catalog, selection: profiles, options } = await profileRequest(scene, selection, useApp.getState(), plate);
  // The plate combo's `curr_bed_type` is part of the project config the slice composes.
  // So are the dual-nozzle volume types and filament map.
  const project: ConfigOverrides = {
    ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
    ...extruderOverrides(selection, presetFilamentSlots(scene.settings)),
  };
  const request = { ...options, overrides: await overrideTokens({ ...overrides, ...project }) };
  const { plater } = useApp.getState();
  return plater
    ? plater.sliceWithProfiles(catalog, profiles, request)
    : slicer.sliceWithProfiles(file.bytes, file.name, catalog, profiles, request);
}

/**
 * Values of the selected presets as the preset slice composes them (`PresetBundle::full_config`),
 * typed where decoded, for the process tab to show and edit.
 */
export async function presetValues(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  sources: CatalogSources,
): Promise<OptionMap> {
  const plater = useApp.getState().plater;
  const { catalog, selection: profiles, options } = await profileRequest(scene, selection, sources);
  const settings = plater
    ? await plater.profileSettings(catalog, profiles, options)
    : await slicer.profileSettings(file.bytes, file.name, catalog, profiles, options);
  return { ...settings, ...(await decodeOptions(useApp.getState().configDefs!, settings)) };
}

/**
 * The scene as the preset slice places it on the selected printer's bed: an STL centered like
 * one model loaded on an empty plate (Plater.cpp:7149-7160), with the composed config's bed.
 */
export async function placedScene(
  file: ModelFile,
  scene: Scene,
  selection: PresetSelection,
  sources: CatalogSources,
): Promise<Scene> {
  const { catalog, selection: profiles, options } = await profileRequest(scene, selection, sources);
  return slicer.placementScene(file.bytes, file.name, catalog, profiles, options);
}

/** Names of the imported presets of one `type`, for the "User presets" group. */
export function importedNames(
  imports: readonly ParsedPresetBundle[],
  type: "machine" | "process" | "filament",
): Set<string> {
  return new Set(
    imports.flatMap(({ profiles }) =>
      profiles.filter((profile) => profile.type === type).map((profile) => profile.name as string),
    ),
  );
}
