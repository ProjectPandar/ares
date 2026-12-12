/**
 * The layer slider's tick edits: the menu's filament change and the deletions,
 * committed as `EVT_CUSTOMEVT_TICKSCHANGED` does (Plater.cpp:8195-8215). See
 * docs/architecture/web-layer-ticks.md.
 */
import type { LayerTick } from "@ares-slicer/wasm";
import { tickMarkers } from "../preview/layerTicks";
import { type AppState, useApp } from "./store";

/**
 * The 0-based plate's ticks and the slider's mode for it, read when the Preview
 * shows the plate (`SetTicksValues` after `update_layers_slider_mode`). A plate
 * the session has since left keeps its own.
 */
export async function loadPlateTicks(plate: number) {
  const { plater } = useApp.getState();
  if (!plater) {
    useApp.setState({ plateTicks: null });
    return;
  }
  const plateTicks = await plater.plateTicks(plate);
  const state = useApp.getState();
  if (state.plater === plater && state.currentPlate === plate) useApp.setState({ plateTicks });
}

/**
 * `PartPlate::update_slice_result_valid_state(false)` for the current plate
 * alone (Plater.cpp:8205-8210): the other plates keep their results, and the
 * plate's own G-code stays on screen until it is sliced again, as the viewer
 * keeps an invalidated plate's result.
 */
function droppedCurrentSlice({ plateSlices, currentPlate }: AppState) {
  const kept = { ...plateSlices };
  delete kept[currentPlate];
  return { plateSlices: kept };
}

/**
 * The slider's commit: the whole tick set replaces the current plate's entry
 * (`plates_custom_gcodes[curr_plate_index] = GetTicksValues()`, Plater.cpp:8200).
 * Every tick takes the slider's Z at its layer, and a tick the slider dropped
 * (past the top layer, or behind another on its layer) is not committed
 * (`GetTicksValues`, IMSlider.cpp:255-270).
 */
async function commitTicks(zs: Float32Array, ticks: readonly LayerTick[]) {
  const { plater, currentPlate, plateTicks } = useApp.getState();
  if (!plater || !plateTicks) return;
  const committed = tickMarkers(ticks, zs).map(({ layer, tick }) => ({ ...tick, printZ: zs[layer] }));
  await plater.setPlateTicks(currentPlate, { mode: plateTicks.mode, ticks: committed });
  if (useApp.getState().plater !== plater) return;
  useApp.setState(droppedCurrentSlice(useApp.getState()));
  await loadPlateTicks(currentPlate);
}

/**
 * "Filament N" of the slider's add menu: a ToolChange tick at the thumb's layer
 * with that filament and its colour (`add_code_as_tick(ToolChange, filament)`,
 * IMSlider.cpp:424-449, `add_tick` and `get_color_for_tick`, TickCode.cpp:102-127).
 * The colour is the project config's `filament_colour`
 * (`get_extruder_colors_from_plater_config`, Plater.cpp:21869-21882).
 */
export async function addFilamentChange(zs: Float32Array, layer: number, filament: number, colour: string) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const added: LayerTick = { printZ: zs[layer], type: "ToolChange", extruder: filament, color: colour, extra: "" };
  await commitTicks(zs, [...ticks, added]);
}

/** "Delete Filament Change" and the delete icon (`delete_tick`, IMSlider.cpp:451-455). */
export async function deleteTick(zs: Float32Array, layer: number) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const kept = tickMarkers(ticks, zs).filter((marker) => marker.layer !== layer);
  await commitTicks(
    zs,
    kept.map(({ tick }) => tick),
  );
}
