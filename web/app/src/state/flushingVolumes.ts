/**
 * The Flushing volumes dialog's data and OK (WipeTowerDialog.cpp). See docs/architecture/web-flushing-volumes-dialog.md.
 */
import type { FilamentSlotState, FlushingVolumes, FlushingVolumesRoute, PresetCatalog } from "@ares-slicer/wasm";
import { extruderOverrides } from "./extruders";
import { editFilamentSlots } from "./filamentAssignment";
import { applyLayout } from "./plates";
import { presetCatalog } from "./presetCatalog";
import { projectFilamentState, saveSelection } from "./presetPersistence";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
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

/** The project the last slot edit stored for its selection, which later edits build on. */
let remembered: { selection: PresetSelection; project: Partial<FilamentSlotState> } | undefined;

/**
 * `export_selections` after a slot edit (PresetBundle.cpp:4264-4292): the session's colour keys and the composed flush
 * keys, verbatim, over the selection's palette. The colour keys are stored at once over what the last edit stored;
 * the flush keys follow when the composition returns, unless another slot edit came first.
 */
export async function rememberSlotEdit() {
  const { presetSelection: selection, scene } = useApp.getState();
  const slots = scene?.filamentSlots;
  if (!selection || !scene || !slots?.edited) return;
  const base = remembered?.selection === selection ? remembered.project : selection.filamentProject;
  const project = { ...(base ?? projectFilamentState(scene.settings)), ...slots.palette };
  const edit = { selection, project };
  remembered = edit;
  saveSelection(selection, project);
  const data = await loadFlushingVolumes();
  if (!data || remembered !== edit || useApp.getState().presetSelection !== selection) return;
  remembered = { selection, project: { ...project, ...data.stored } };
  saveSelection(selection, remembered.project);
}

/** `open_flushing_dialog` after OK (WipeTowerDialog.cpp:273-290): stores each nozzle's matrix and multiplier. */
export async function storeFlushingVolumes(matrices: number[][], multipliers: number[]) {
  await editFilamentSlots({ kind: "flush", matrices, multipliers });
  await rememberSlotEdit();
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
 * The project the selection's next preset change starts from: what the last slot edit stored for it while a session
 * reopened for each selection (an STL or STEP) drops its edits, as upstream keeps project_config.
 */
export function selectionProject(selection: PresetSelection) {
  const { filamentProject } = selection;
  const reopens = useApp.getState().scene?.format !== "3mf";
  return filamentProject && reopens && remembered?.selection === selection
    ? { ...filamentProject, ...remembered.project }
    : filamentProject;
}

/**
 * `auto_calc_flushing_volumes` with auto_calculate_flush = all (Plater.cpp:6988-7026): the 1-based `slot`'s
 * transitions after a filament preset change (13136-13137), else every slot's after a printer change (13035-13036).
 * It runs on the preset bundle's project config, which update_compatible has filled, whether or not a model is
 * loaded. A 3MF session, which outlives the change, records the recalculation after its own slot edits, which it
 * overwrites as on the one project config upstream keeps. export_selections then stores the result (7020).
 */
export async function recalculateFlushingVolumes(slot?: number, stillSelected = () => true) {
  const selection = useApp.getState().presetSelection;
  if (!selection) return;
  const project = await recalculatedProject(selection, slot);
  if (!project || !stillSelected() || useApp.getState().presetSelection !== selection) return;
  const recalculated = { ...selection, filamentProject: project };
  useApp.setState({ presetSelection: recalculated });
  saveSelection(recalculated);
  await recordRecalculation(slot);
}

/** The `selection`'s flush data with the 1-based `slot`'s transitions recalculated, else every slot's. */
export async function recalculatedProject(selection: PresetSelection, slot?: number) {
  const project = selection.filamentProject;
  if (!project) return undefined;
  const overrides = await overrideTokens({
    ...(selection.bedType === undefined ? {} : { curr_bed_type: selection.bedType }),
    ...project,
    ...extruderOverrides(selection, selection.filaments.length),
  });
  const stored = await (
    await presetCatalog()
  ).recalculateFlushingVolumes(
    { machine: selection.printer, process: selection.process ?? "", filaments: selection.filaments },
    { seed: 0, placement: "none", overrides },
    slot,
  );
  return { ...project, ...stored };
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
