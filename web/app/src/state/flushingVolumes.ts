/**
 * The Flushing volumes dialog's data and OK (WipeTowerDialog.cpp). See docs/architecture/web-flushing-volumes-dialog.md.
 */
import type { FlushingVolumes, FlushingVolumesRoute, PresetCatalog } from "@ares-slicer/wasm";
import { editFilamentSlots } from "./filamentAssignment";
import { presetCatalog } from "./presetCatalog";
import { projectFilamentState, saveSelection } from "./presetPersistence";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { type AppState, useApp } from "./store";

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
 * `export_selections` after a slot edit (PresetBundle.cpp:4264-4292): the session's colour keys and the composed flush
 * keys, verbatim, over the selection's palette.
 */
export async function rememberSlotEdit() {
  const { presetSelection } = useApp.getState();
  if (!presetSelection) return;
  const data = await loadFlushingVolumes();
  const { presetSelection: selection, scene } = useApp.getState();
  if (!data || selection !== presetSelection || !scene?.filamentSlots?.edited) return;
  saveSelection(selection, {
    ...(selection.filamentProject ?? projectFilamentState(scene.settings)),
    ...scene.filamentSlots.palette,
    ...data.stored,
  });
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
