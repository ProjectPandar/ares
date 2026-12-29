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
  deleteSavedPreset,
  importedNames,
  presetCatalog,
  publishPreset,
  publishProcess,
  restoreSavedProcesses,
  startupPresetCatalog,
  updateInstalledFilaments,
  updateSystemPrinters,
  warmProjectPresetBundle,
} from "./presetCatalog";
import { projectFilamentState, rememberedSelection, saveSelection } from "./presetPersistence";
import { overrideTokens } from "./presetSlice";
import {
  recalculatedProject,
  recalculateFlushingVolumes,
  recordRecalculation,
  selectionProject,
} from "./flushingVolumes";
import { seedNozzleCount } from "./nozzleCount";
import { printerBedType, updatePrinterPanel } from "./printer";
import { clearFilamentSlotName, replaceFilamentSlotName } from "./filamentPresetSlots";
import { mayReplaceProcess } from "./processDraft";
import { slicer } from "./slicer";
import { invalidatedSlices, type PresetSelection, useApp } from "./store";
import { canonical } from "./canonical";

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
    const values = await catalog.presetValues("filament", presets.filaments, [
      "filament_type",
      "filament_vendor",
      "filament_is_support",
    ]);
    const filamentInfo = new Map(
      presets.filaments.map((name, index) => {
        const support = firstString(values[index], "filament_is_support");
        return [
          name,
          {
            type: firstString(values[index], "filament_type") ?? "",
            vendor: firstString(values[index], "filament_vendor") ?? "",
            isSupport: support === "1" || support?.toLowerCase() === "true",
          },
        ];
      }),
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
      const changed =
        canonical(current.filaments) !== canonical(filaments) ||
        canonical(current.filamentProject) !== canonical(filamentProject);
      useApp.setState({
        ...(changed ? { presetSelection: { ...current, filaments, filamentProject } } : {}),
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
  await filamentPicksCommitted();
  await updateCompatible();
}

let printerSelectionRequest = 0;
let acceptedPrinterSelection = 0;

/**
 * Selects a user or system printer with the selection `remembered` for it (`rememberedSelection`), by default its
 * own; `null` returns to the project's presets. update_compatible(Always) keeps the remembered print while compatible, else picks the one
 * PreferedPrintProfileMatch prefers against the printer's default_print_profile (PresetBundle.cpp:8837-8838).
 */
export function selectPrinter(printer: string | null, stored?: PrinterSettings, chosen = false) {
  return requestPrinterSelection(() => printer, stored, chosen);
}

/**
 * `chosen`: the plater combo chose the printer (Plater::priv::on_select_preset), which recalculates every slot's
 * flushing volumes when the printer changes (Plater.cpp:13035-13036); loading the selections does not.
 */
async function requestPrinterSelection(
  resolve: () => string | null | Promise<string>,
  stored?: PrinterSettings,
  chosen = false,
) {
  const request = ++printerSelectionRequest;
  // Show filtering in the selection event without replacing the previous compatibility result. A pending filament
  // pick commits first: its event ran to its end before this one started.
  useApp.setState({ printerSelectionPending: true });
  await filamentPicksCommitted();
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
    if (chosen && printer !== null && printer !== previous?.printer && stillSelected())
      await recalculateFlushingVolumes(undefined, stillSelected);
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
  }
  await seedNozzleCount();
  if (selection) await updateCompatible(remembered?.project, stillSelected);
  if (stillSelected()) saveSelection();
}

/**
 * Selects the printer a printer model item stands for, resolved from the `current` printer
 * (Plater::priv::on_select_preset, Plater.cpp:9565-9572).
 */
export function selectPrinterModel(model: string, current: CurrentPrinter, variant = "") {
  // Plater::priv::on_select_preset resolves the model and selects its preset in the selection event (Plater.cpp:13016-13031).
  return requestPrinterSelection(
    async () => {
      const printer = await (await presetCatalog()).similarPrinterPreset(model, variant, current);
      if (printer === null) {
        throw new Error(
          variant ? "Configuration incompatible" : `No printer preset of model "${model}" for "${current.name}"`,
        );
      }
      return printer;
    },
    undefined,
    true,
  );
}

/** Selects a process of the compatible list; filaments are filtered against it. */
export async function selectProcess(process: string) {
  if (useApp.getState().presetSelection?.process === process || !(await mayReplaceProcess(process))) return;
  await activateProcess(process);
}

async function activateProcess(process: string, remember = true) {
  await filamentPicksCommitted();
  const { presetSelection, slice } = useApp.getState();
  if (!presetSelection) return;
  useApp.setState({
    presetSelection: { ...presetSelection, process },
    processDraft: {},
    filamentDraft: {},
    filamentDraftName: "",
    ...invalidatedSlices(slice),
  });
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

/** Save As/overwrite of a Filament preset from the settings dialog. */
export async function saveFilamentPreset(
  source: string,
  name: string,
  slot: number,
  options: { overwrite?: boolean; detach?: boolean; save_to_project?: boolean; active_printer?: string },
) {
  const { presetSelection, filamentDraft, vendors } = useApp.getState();
  const selectionCurrent = () => {
    const state = useApp.getState();
    return (
      presetSelection?.filaments[slot] === source &&
      state.presetSelection?.printer === presetSelection.printer &&
      state.vendors === vendors &&
      state.filamentDraft === filamentDraft
    );
  };
  const projectMode = presetSelection === null;
  const current = projectMode
    ? () => {
        const state = useApp.getState();
        return state.filamentDraft === filamentDraft && state.vendors === vendors;
      }
    : selectionCurrent;
  await publishPreset(
    "filament",
    source,
    name,
    await overrideTokens(filamentDraft),
    () => {
      if (!current()) throw new Error("The filament selection or edits changed. Try again.");
      const state = useApp.getState();
      if (!state.presetSelection) {
        const scene = state.scene;
        const names =
          scene?.filamentSlots?.slots.map((entry) => entry.preset) ??
          (Array.isArray(scene?.settings?.project?.filament_settings_id)
            ? (scene.settings.project.filament_settings_id as unknown[]).map(String)
            : []);
        const replaced = replaceFilamentSlotName(names, source, name);
        if (replaced.length === names.length && replaced[slot] === source) replaced[slot] = name;
        useApp.setState(({ slice }) => ({
          overrides: { ...state.overrides, filament_settings_id: replaced },
          filamentDraft: {},
          filamentDraftName: "",
          ...invalidatedSlices(slice),
        }));
        return;
      }
      const filaments = replaceFilamentSlotName(state.presetSelection.filaments, source, name);
      if (filaments[slot] === source) filaments[slot] = name;
      const next = { ...state.presetSelection, filaments };
      useApp.setState({ presetSelection: next, filamentDraft: {}, filamentDraftName: "" });
      saveSelection(next);
    },
    options,
  );
  if (useApp.getState().presetSelection?.filaments[slot] === name) await updateCompatible();
}

/** Delete a saved user Filament preset and replace its slot with a compatible filament. */
export async function deleteFilamentPreset(name: string) {
  const selection = useApp.getState().presetSelection;
  if (!selection) {
    const state = useApp.getState();
    const scene = state.scene;
    const names =
      scene?.filamentSlots?.slots.map((entry) => entry.preset) ??
      (Array.isArray(scene?.settings?.project?.filament_settings_id)
        ? (scene.settings.project.filament_settings_id as unknown[]).map(String)
        : []);
    const remaining = clearFilamentSlotName(names, name);
    const catalog = await presetCatalog();
    const chosen = await catalog.selectCompatibleFilaments(
      String(scene?.settings?.printer?.printer_settings_id ?? ""),
      String(scene?.settings?.process?.print_settings_id ?? ""),
      remaining.length ? remaining : [""],
      [...state.installedFilaments],
    );
    const filled = remaining.map((entry, index) => (entry === "" ? (chosen[index] ?? "") : entry));
    await deleteSavedPreset("filament", name);
    useApp.setState(({ slice }) => ({
      overrides: { ...state.overrides, filament_settings_id: filled },
      filamentDraft: {},
      filamentDraftName: "",
      ...invalidatedSlices(slice),
    }));
    return;
  }
  await deleteSavedPreset("filament", name);
  const state = useApp.getState();
  const current = state.presetSelection;
  if (!current) return;
  const filaments = clearFilamentSlotName(current.filaments, name);
  if (filaments.some((filament) => filament === "")) {
    const catalog = await presetCatalog();
    const chosen = await catalog.selectCompatibleFilaments(current.printer, current.process, filaments, [
      ...useApp.getState().installedFilaments,
    ]);
    for (let index = 0; index < filaments.length; index += 1) {
      if (filaments[index] === "") filaments[index] = chosen[index] ?? "";
    }
  }
  const next = { ...current, filaments };
  useApp.setState({ presetSelection: next, filamentDraft: {}, filamentDraftName: "" });
  saveSelection(next);
  await updateCompatible();
}

let filamentPicks: Promise<void> = Promise.resolve();

/** Settles once every queued filament pick has committed. A later selection change awaits it before it reads. */
export function filamentPicksCommitted() {
  return filamentPicks;
}

/**
 * Selects slot `slot`'s filament preset and commits it once, with the slot's recalculated flushing volumes, as
 * on_select_preset does in the combo's own event (Plater.cpp:13136-13138). Picks commit in order.
 */
export function selectFilament(slot: number, filament: string) {
  const pick = filamentPicks.then(() => commitFilamentPick(slot, filament));
  filamentPicks = pick.catch(() => undefined);
  return pick;
}

async function commitFilamentPick(slot: number, filament: string) {
  const selection = useApp.getState().presetSelection;
  if (!selection) return;
  const filaments = [...selection.filaments];
  filaments[slot] = filament;
  const previous = selectionProject(selection);
  let project = previous;
  let failure: Error | undefined;
  try {
    project = (await recalculatedProject({ ...selection, filaments, filamentProject: previous }, slot + 1)) ?? previous;
  } catch (error) {
    failure = error as Error;
  }
  // A field patch (plate type, extruder settings) may have landed meanwhile; the pick writes only its own fields.
  const current = useApp.getState().presetSelection;
  if (!current) return;
  const picked = [...current.filaments];
  picked[slot] = filament;
  const committed = { ...current, filaments: picked, filamentProject: project };
  const recorded = failure ? undefined : recordRecalculation(slot + 1);
  useApp.setState({ presetSelection: committed, filamentDraft: {}, filamentDraftName: "" });
  saveSelection(committed);
  if (failure) throw failure;
  await recorded;
}
