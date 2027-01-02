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
  publishProcess,
  restoreSavedProcesses,
  startupPresetCatalog,
  updateInstalledFilaments,
  updateSystemPrinters,
  warmProjectPresetBundle,
} from "./presetCatalog";
import { projectFilamentState, rememberedSelection, saveSelection } from "./presetPersistence";
import { overrideTokens } from "./presetSlice";
import { recalculatedProject, recalculateFlushingVolumes } from "./flushingVolumes";
import { filamentPicksCommitted, queueFilamentEdit } from "./filamentQueue";
import { currentPreferences } from "./preferenceActions";
import { seedNozzleCount } from "./nozzleCount";
import { printerBedType, updatePrinterPanel } from "./printer";
import {
  confirmFilamentSwitch,
  confirmPrinterLeave,
  confirmProcessDependentLeave,
  confirmProcessLeave,
} from "./presetSwitch";
import { slicer } from "./slicer";
import { invalidatedSlices, type PresetSelection, useApp } from "./store";
import { canonical } from "./canonical";
import { storeImportedBedFiles } from "./bedFiles";
import { currentFilamentDraft, showNotice } from "./unsavedChanges";
import type { ConfigOverrides } from "@ares-slicer/wasm";

export { filamentPicksCommitted } from "./filamentQueue";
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
      addImportFiles([{ input: file.bytes, filename: file.filename, parsed, key }]);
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
export async function updateCompatible(
  project?: Partial<FilamentSlotState>,
  stillSelected = () => true,
  mode: "always" | "never" = "always",
) {
  const selection = useApp.getState().presetSelection;
  if (!selection) {
    useApp.setState({ compatible: null });
    return;
  }
  useApp.setState({ compatible: { status: "filtering" } });
  try {
    const catalog = await presetCatalog();
    if (!stillSelected()) return;
    const start = performance.now();
    const presets = await catalog
      .filterCompatible(selection.printer, selection.process)
      .finally(() => performance.measure("ares:filter-compatible-presets", { start }));
    if (!stillSelected()) return;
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
    if (mode === "never") {
      if (stillSelected() && filtered(selection)) {
        useApp.setState({ compatible: { status: "done", presets, filamentInfo } });
      }
      return;
    }
    const { scene, installedFilaments } = useApp.getState();
    const selected = await catalog.selectCompatibleFilaments(
      selection.printer,
      selection.process,
      selection.filaments,
      [...installedFilaments],
    );
    if (!stillSelected()) return;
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
      useApp.setState(({ slice }) => ({
        ...(changed
          ? { presetSelection: { ...current, filaments, filamentProject }, ...invalidatedSlices(slice) }
          : {}),
        compatible: { status: "done", presets, filamentInfo },
      }));
    }
  } catch (error) {
    if (stillSelected() && filtered(selection)) {
      useApp.setState({ compatible: { status: "error", error: (error as Error).message } });
    }
  }
}

/** MainFrame::load_config_file: adds the readable files' presets and shows the result dialog. */
export async function importPresetFiles(files: File[]) {
  try {
    const inputs = await Promise.all(files.map(async (file) => new Uint8Array(await file.arrayBuffer())));
    const result = await slicer.parsePresetImport(
      inputs,
      files.map((file) => file.name),
    );
    const entries = result.accepted.map((index, bundleIndex) => ({
      filename: files[index].name,
      bytes: inputs[index],
      parsed: result.bundles[bundleIndex],
    }));
    const collision = collidingSavedProcess(entries.map(({ parsed }) => parsed));
    if (collision !== undefined) throw new Error(`Import conflicts with saved Process preset "${collision}".`);
    const keys = await saveImports(entries.map(({ filename, bytes }) => ({ filename, bytes })));
    for (const { parsed: bundle } of entries) await storeImportedBedFiles(bundle);
    addImportFiles(
      entries.map(({ filename, bytes, parsed }, index) => ({
        input: bytes,
        filename,
        parsed,
        key: keys[index],
      })),
    );
    useApp.setState(({ presetImports }) => ({
      presetImports: [...presetImports, ...entries.map(({ parsed }) => parsed)],
      loadError: undefined,
    }));
    await filamentPicksCommitted();
    await updateCompatible();
    const count = result.imported;
    const message =
      count === 1
        ? "There is 1 config imported. (Only non-system and compatible configs)"
        : `There are ${count} configs imported. (Only non-system and compatible configs)`;
    const text =
      count === 0
        ? `${message}\nHint: Make sure you have added the corresponding printer before importing the configs.`
        : message;
    void showNotice("Import result", text);
  } catch (error) {
    useApp.setState({ loadError: (error as Error).message });
  }
}
let printerSelectionRequest = 0;
let acceptedPrinterSelection = 0;

/**
 * Selects a user or system printer with the selection `remembered` for it (`rememberedSelection`), by default its
 * own; `null` returns to the project's presets. update_compatible(Always) keeps the remembered print while compatible, else picks the one
 * PreferedPrintProfileMatch prefers against the printer's default_print_profile (PresetBundle.cpp:8837-8838).
 */
export function selectPrinter(printer: string | null, stored?: PrinterSettings, chosen = false, prompt = true) {
  return requestPrinterSelection(() => printer, stored, chosen, prompt);
}

/** `Tab::select_preset("", true)` after deleting the selected printer; no combo flush recalculation. */
export function selectPrinterAfterDelete(printer: string | null) {
  return requestPrinterSelection(() => printer, undefined, false, false);
}

export async function printerBaseName(printer: string): Promise<string> {
  return (await (await presetCatalog()).presetInfo("machine", printer).catch(() => null))?.base ?? printer;
}

/**
 * `chosen`: the plater combo chose the printer (Plater::priv::on_select_preset), which recalculates every slot's
 * flushing volumes when the printer changes (Plater.cpp:13035-13036); loading the selections does not.
 */
async function requestPrinterSelection(
  resolve: () => string | null | Promise<string>,
  stored?: PrinterSettings,
  chosen = false,
  prompt = true,
) {
  const request = ++printerSelectionRequest;
  // Show filtering in the selection event without replacing the previous compatibility result. A pending filament
  // pick commits first: its event ran to its end before this one started.
  useApp.setState({ printerSelectionPending: true });
  await filamentPicksCommitted();
  const { file, scene, presetSelection: previous } = useApp.getState();
  // The edited printer of the original: without a selection, the opened project's.
  const before =
    previous?.printer ??
    firstString(scene?.settings?.printer, "printer_settings_id") ??
    firstString(scene?.settings?.project, "printer_settings_id");
  const isLatest = () => request === printerSelectionRequest;
  const stillChoosing = () => {
    const { file: currentFile, presetSelection } = useApp.getState();
    return isLatest() && currentFile === file && presetSelection?.printer === previous?.printer;
  };
  let stillRelevant = stillChoosing;
  try {
    const printer = await resolve();
    if (!stillChoosing()) return;
    const saved = printer === null ? undefined : storedConfig.printers[printer];
    const remember = currentPreferences().rememberPrinterConfig;
    let remembered: ReturnType<typeof rememberedSelection> | null;
    if (printer === null) remembered = null;
    else if (!remember && previous) {
      const fallback = rememberedSelection(undefined);
      remembered = {
        ...fallback,
        process: previous.process ?? "",
        filaments: previous.filaments,
        project: {
          ...fallback.project,
          ...(previous.filamentProject ?? projectFilamentState(scene?.settings ?? null)),
        },
      };
    } else remembered = rememberedSelection(stored ?? saved);
    const process =
      printer && remembered
        ? ((await (await presetCatalog()).compatiblePrint(printer, remembered.process).catch(() => null)) ?? undefined)
        : undefined;
    const leave = prompt
      ? await confirmPrinterLeave(printer, process, remembered?.filaments)
      : { allowed: true, processDraft: {}, filamentDrafts: {} };
    if (!stillChoosing() || !leave.allowed) return;

    acceptedPrinterSelection = request;
    // A later choice can be cancelled without replacing the accepted selection.
    const stillSelected = () => {
      const { file: currentFile, presetSelection } = useApp.getState();
      return (
        acceptedPrinterSelection === request && currentFile === file && (presetSelection?.printer ?? null) === printer
      );
    };
    stillRelevant = stillSelected;
    await queueFilamentEdit(async () => {
      await applyPrinterSelection(printer, process, remembered, saved?.bedType, stillSelected, leave);
      if (
        chosen &&
        printer !== null &&
        printer !== before &&
        stillSelected() &&
        currentPreferences().autoCalculateFlush === "all"
      )
        await recalculateFlushingVolumes(undefined, stillSelected);
    });
  } catch (error) {
    if (stillRelevant()) useApp.setState({ compatible: { status: "error", error: (error as Error).message } });
  } finally {
    if (isLatest() && useApp.getState().printerSelectionPending) useApp.setState({ printerSelectionPending: false });
  }
}

async function applyPrinterSelection(
  printer: string | null,
  process: string | undefined,
  remembered: ReturnType<typeof rememberedSelection> | null,
  bedType: string | undefined,
  stillSelected: () => boolean,
  leave: { processDraft: ConfigOverrides; filamentDrafts: Record<string, ConfigOverrides> },
) {
  const { presetSelection: before, plater } = useApp.getState();
  // `Tab::select_preset` loads the chosen printer's slots (update_selections, Tab.cpp:7782-7784), so the opened
  // project's own wait for its presets.
  if (plater && (before === null) !== (printer === null))
    void plater.editFilamentSlots({ kind: printer === null ? "return_to_project" : "leave_project" });
  useApp.setState(({ slice }) => ({
    presetSelection: printer && remembered ? { printer, process, filaments: remembered.filaments } : null,
    compatible: printer && remembered ? { status: "filtering" } : null,
    printerSelectionPending: false,
    processDraft: leave.processDraft,
    filamentDrafts: leave.filamentDrafts,
    ...(before?.printer === printer ? {} : { printerDraft: {} }),
    ...invalidatedSlices(slice),
  }));
  // Keep filtering visible until the selected printer has its effective plate type.
  await updatePrinterPanel(stillSelected);
  const { presetSelection: selection, printerPanel } = useApp.getState();
  if (!stillSelected()) return;
  if (selection) {
    const base = await printerBaseName(selection.printer);
    if (!stillSelected()) return;
    useApp.setState({
      presetSelection: {
        ...selection,
        printerBase: base,
        bedType: printerBedType(bedType),
        ...selectionExtruders(selection.printer, printerPanel, base),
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

/** `Sidebar::priv::switch_diameter_to` (Plater.cpp:1944, v2.5.5): a nozzle pick switches
 * to `PresetBundle::get_printer_preset_of_variant`, preferring the user preset of the variant. */
export function selectPrinterVariant(current: CurrentPrinter, variant: string) {
  return requestPrinterSelection(
    async () => {
      const printer = await (await presetCatalog()).printerPresetOfVariant(variant, current);
      if (printer === null) throw new Error("Configuration incompatible");
      return printer;
    },
    undefined,
    true,
  );
}

/** Selects a process of the compatible list; filaments are filtered against it. */
export async function selectProcess(process: string) {
  if (useApp.getState().presetSelection?.process === process) return;
  const leave = await confirmProcessLeave(process);
  if (!leave.allowed) return;
  await activateProcess(process, true, "always", leave);
}

async function activateProcess(
  process: string,
  remember = true,
  mode: "always" | "never" = "always",
  drafts?: { processDraft: ConfigOverrides; filamentDrafts: Record<string, ConfigOverrides> },
) {
  await filamentPicksCommitted();
  const state = useApp.getState();
  const { presetSelection, slice } = state;
  if (!presetSelection) return;
  useApp.setState({
    presetSelection: { ...presetSelection, process },
    processDraft: drafts?.processDraft ?? {},
    ...(drafts ? { filamentDrafts: drafts.filamentDrafts } : {}),
    ...invalidatedSlices(slice),
  });
  await updateCompatible(undefined, () => true, mode);
  if (remember && useApp.getState().presetSelection?.process === process) saveSelection();
}

/** Tab::delete_preset for a process: replacement then update_compatible(Always). */
export async function deleteProcessPreset(name: string) {
  const state = useApp.getState();
  if (state.presetSelection?.process !== name) {
    await deleteSavedPreset("process", name);
    return;
  }
  const catalog = await presetCatalog();
  const replacement = await catalog.presetDeleteReplacement("process", name, [...state.installedFilaments]);
  const current = useApp.getState().presetSelection;
  if (!current) return;
  const preferred = replacement
    ? await catalog.compatiblePrint(current.printer, replacement).catch(() => replacement)
    : replacement;
  if (!preferred) return;
  const leave = await confirmProcessDependentLeave(preferred);
  if (!leave.allowed) return;
  await deleteSavedPreset("process", name);
  useApp.setState(({ slice }) => ({
    presetSelection: { ...current, process: preferred },
    processDraft: {},
    filamentDrafts: leave.filamentDrafts,
    ...invalidatedSlices(slice),
  }));
  saveSelection();
  await updateCompatible();
}

export async function saveProcessAs(
  source: string,
  name: string,
  options: {
    overwrite?: boolean;
    detach?: boolean;
    save_to_project?: boolean;
    active_printer?: string;
    active_process?: string;
    installed_filaments?: string[];
  } = {},
  edits?: ConfigOverrides,
) {
  const { presetSelection, processDraft, vendors } = useApp.getState();
  const draft = edits ?? processDraft;
  const current = () => {
    const state = useApp.getState();
    return (
      presetSelection?.process === source &&
      state.presetSelection?.process === source &&
      state.presetSelection.printer === presetSelection.printer &&
      state.vendors === vendors &&
      (edits !== undefined || state.processDraft === processDraft)
    );
  };
  await publishProcess(
    source,
    name,
    await overrideTokens(draft),
    () => {
      if (!current()) throw new Error("The process selection or edits changed. Try again.");
      saveSelection({ ...useApp.getState().presetSelection!, process: name });
    },
    options,
  );
  if (current()) await activateProcess(name, false, "never");
}

export { deleteFilamentPreset, saveFilamentPreset } from "./filamentPresetActions";

/**
 * Selects slot `slot`'s filament preset and commits it once, with the slot's recalculated flushing volumes, as
 * on_select_preset does in the combo's own event (Plater.cpp:13136-13138). Picks commit in order.
 */
export function selectFilament(slot: number, filament: string) {
  return queueFilamentEdit(() => commitFilamentPick(slot, filament));
}

async function commitFilamentPick(slot: number, filament: string) {
  const state = useApp.getState();
  const selection = state.presetSelection;
  if (!selection) return;
  if (selection.filaments[slot] === filament) return;
  let draftsAfter: Record<string, ConfigOverrides> | undefined;
  if (selection.filaments.length === 1) {
    const active = currentFilamentDraft(state);
    if (active && active[0] !== filament) {
      const leave = await confirmFilamentSwitch(active[0], active[1], filament);
      if (!leave.allowed) return;
      draftsAfter = leave.filamentDrafts;
    }
  }
  const filaments = [...selection.filaments];
  filaments[slot] = filament;
  let project = selection.filamentProject;
  let failure: Error | undefined;
  if (currentPreferences().autoCalculateFlush === "all") {
    try {
      project = (await recalculatedProject({ ...selection, filaments }, [slot + 1])) ?? project;
    } catch (error) {
      failure = error as Error;
    }
  }
  // A field patch (plate type, extruder settings) may have landed meanwhile; the pick writes only its own fields.
  const currentState = useApp.getState();
  const current = currentState.presetSelection;
  if (!current) return;
  const picked = [...current.filaments];
  picked[slot] = filament;
  const committed = { ...current, filaments: picked, filamentProject: project };
  useApp.setState({
    presetSelection: committed,
    filamentDrafts: draftsAfter ?? currentState.filamentDrafts,
    ...invalidatedSlices(currentState.slice),
  });
  saveSelection(committed);
  if (failure) throw failure;
}
