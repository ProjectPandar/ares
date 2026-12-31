/**
 * The Flushing volumes dialog's data and OK (WipeTowerDialog.cpp). See docs/architecture/web-flushing-volumes-dialog.md.
 */
import type { FilamentSlotEdit, FlushingVolumes, FlushingVolumesRoute, PresetCatalog } from "@ares-slicer/wasm";
import { extruderOverrides } from "./extruders";
import { editFilamentSlots } from "./filamentAssignment";
import { queueFilamentEdit } from "./filamentQueue";
import { currentPreferences } from "./preferenceActions";
import { presetCatalog } from "./presetCatalog";
import { applyLayout } from "./plates";
import { saveProjectSlots, saveSelection } from "./presetPersistence";
import { overrideTokens, presetEdits, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { sessionConfigApplied } from "./sessionConfig";
import { type AppState, type PresetSelection, useApp } from "./store";

/** What the dialog's data depends on. */
export type FlushingInputs = Pick<AppState, "plater" | "presetSelection" | "overrides" | "processDraft">;

/**
 * The dialog's data in the composition Save Project uses (`projectBytes`): the selected presets, else the project's
 * own presets, else (a batch of STL files or a STEP file) the session's settings.
 */
export async function loadFlushingVolumes(
  { plater, presetSelection, overrides, processDraft }: FlushingInputs = useApp.getState(),
): Promise<FlushingVolumes | undefined> {
  const { file, scene } = useApp.getState();
  if (!plater || !scene || !file) return undefined;
  let route: FlushingVolumesRoute<PresetCatalog>;
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene, presetSelection, processDraft);
    route = { catalog: await presetCatalog(), selection: profiles, options: request };
  } else {
    const tokens = await overrideTokens(overrides);
    route =
      file.kind === "stl-batch" || file.kind === "step"
        ? { overrides: tokens }
        : {
            catalog: await presetCatalog(),
            selection: FROM_PROJECT,
            options: { seed: 0, placement: "none", overrides: tokens },
          };
  }
  if (useApp.getState().plater !== plater) return undefined;
  return plater.flushingVolumes(route);
}

/**
 * Edits the open session's slots, which the selection then takes over (docs/architecture/web-selected-filament-slots.md).
 */
export function commitSlotEdit(edit: FilamentSlotEdit) {
  return queueFilamentEdit(async () => {
    await sessionConfigApplied();
    await editFilamentSlots(edit);
    await takeOverSlots();
  });
}

/**
 * Upstream edits one list of filament presets and one project config in place, and `export_selections` stores them
 * for the printer (PresetBundle.cpp:4465-4560). So the selection takes over the session's edited slots. Without a
 * selection the opened project's own presets keep the edits in the session; they are stored for its printer.
 */
export async function takeOverSlots() {
  const { plater, presetSelection: selection, scene } = useApp.getState();
  const data = await loadFlushingVolumes();
  const current = useApp.getState();
  if (!plater || !data || current.plater !== plater) return;
  // A change of other fields (the plate type, the extruder settings) landed meanwhile.
  if (current.presetSelection !== selection) return takeOverSlots();
  if (!selection) {
    if (scene?.settings) saveProjectSlots(scene.settings, data.stored);
    return;
  }
  const { filaments, ...filamentProject } = data.stored;
  const taken = {
    ...selection,
    filaments,
    filamentProject,
    filamentMap: selection.filamentMap && filamentProject.filament_map.map(String),
  };
  // In one turn, so that no request holds the edits both in its selection and in the session.
  void plater.editFilamentSlots({ kind: "taken_over" });
  useApp.setState({ presetSelection: taken });
  saveSelection(taken);
}

/** `open_flushing_dialog` after OK (WipeTowerDialog.cpp:273-290): stores each nozzle's matrix and multiplier. */
export async function storeFlushingVolumes(matrices: number[][], multipliers: number[]) {
  await commitSlotEdit({ kind: "flush", matrices, multipliers });
}

/**
 * The extruder select's labels (`BuildTextObjStr`, WipeTowerDialog.cpp:403-457): option 0 names extruder 1, option 1
 * extruder 0. `get_toolhead_display_name` (DevConfigUtil.cpp:379-435) reads the model's `tool_head_display_names`,
 * else "Left" for extruder 1 and "Right" for extruder 0. Of the models that ship the names, only the X2D
 * (resources/printers/N6.json:99-110) differs from that fallback (O1C.json, O1C2.json).
 */
export function extruderLabels(modelId: string | undefined): [string, string] {
  return modelId === "N6" ? ["Main extruder", "Auxiliary extruder"] : ["Left extruder", "Right extruder"];
}

/**
 * `auto_calc_flushing_volumes` with auto_calculate_flush = all (Plater.cpp:6988-7026): the 1-based `slot`'s
 * transitions after a filament preset change (13136-13137), else every slot's after a printer change (13035-13036).
 * It runs on the preset bundle's project config, which update_compatible has filled, whether or not a model is
 * loaded. export_selections then stores the result (7020).
 */
export async function recalculateFlushingVolumes(slots?: number[], stillSelected = () => true) {
  const selection = useApp.getState().presetSelection;
  if (!selection) return;
  const project = await recalculatedProject(selection, slots);
  if (!project || !stillSelected() || useApp.getState().presetSelection !== selection) return;
  const recalculated = { ...selection, filamentProject: project };
  useApp.setState({ presetSelection: recalculated });
  saveSelection(recalculated);
}

/** The `selection`'s flush data with the 1-based `slots`' transitions recalculated, else every slot's. */
export async function recalculatedProject(selection: PresetSelection, slots?: number[]) {
  const project = selection.filamentProject;
  if (!project) return undefined;
  const { filamentDrafts, printerDraft } = useApp.getState();
  const edits = await presetEdits(filamentDrafts, printerDraft, selection.printer);
  const overrides = await overrideTokens({
    ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
    ...project,
    ...extruderOverrides(selection, selection.filaments.length),
  });
  const stored = await (
    await presetCatalog()
  ).recalculateFlushingVolumes(
    { machine: selection.printer, process: selection.process ?? "", filaments: selection.filaments },
    { seed: 0, placement: "none", ...(edits.length ? { preset_edits: edits } : {}), overrides },
    slots,
  );
  return { ...project, ...stored };
}

/**
 * `Tab::on_value_change` after a long-retraction option edit (`Tab.cpp:2546-2571`): every slot's
 * transitions are recalculated when `auto_calculate_flush == "all"`, with the edited preset value.
 */
export async function recalculateAfterOptionEdit() {
  if (currentPreferences().autoCalculateFlush !== "all") return;
  await queueFilamentEdit(async () => {
    const state = useApp.getState();
    const selection = state.presetSelection;
    if (!selection) return;
    const filamentDrafts = state.filamentDrafts;
    const printerDraft = state.printerDraft;
    const project = await recalculatedProject(selection);
    const current = useApp.getState();
    if (
      !project ||
      current.presetSelection !== selection ||
      current.filamentDrafts !== filamentDrafts ||
      current.printerDraft !== printerDraft
    )
      return;
    const recalculated = { ...selection, filamentProject: project };
    useApp.setState({ presetSelection: recalculated });
    saveSelection(recalculated);
  });
}

/**
 * Records the recalculation in a held 3MF session. A filament pick starts it in the same turn as its commit, so the
 * worker applies it before any reload the commit starts.
 */
export async function recordRecalculation(slot?: number) {
  const { plater, currentPlate, scene } = useApp.getState();
  if (!plater || scene?.format !== "3mf") return;
  const layout = await plater.editFilamentSlots({ kind: "recalculate", slot });
  if (useApp.getState().plater === plater) applyLayout(layout, currentPlate);
}

/** Opens the flushing volumes dialog from the zero-flush notice's link. */
export async function openFlushingVolumesDialog(): Promise<void> {
  const data = await loadFlushingVolumes();
  if (data) useApp.setState({ flushingVolumesDialog: data });
}
