/**
 * The layer slider's tick edits: the menu's ticks, deletions and loaded-tick clean-up,
 * committed as `EVT_CUSTOMEVT_TICKSCHANGED` does (Plater.cpp:8195-8215). See
 * docs/architecture/web-layer-ticks.md.
 */
import type { LayerTick, PlateTicksSettings, TickType } from "@ares-slicer/wasm";
import { tickMarkers } from "../preview/layerTicks";
import { presetCatalog } from "./presetCatalog";
import { overrideTokens, profileSliceRequest } from "./presetSlice";
import { FROM_PROJECT } from "./projectPresets";
import { type AppState, useApp } from "./store";

async function plateTickSettings(
  plate: number,
  presetSelection: AppState["presetSelection"],
  processDraft: AppState["processDraft"],
  overrides: AppState["overrides"],
): Promise<PlateTicksSettings | undefined> {
  const { file, scene } = useApp.getState();
  if (!file || !scene) return undefined;
  const plateId = scene.plates[plate]?.id;
  if (presetSelection) {
    const { profiles, request } = await profileSliceRequest(scene, presetSelection, processDraft, plateId);
    return [await presetCatalog(), profiles, request];
  }
  const tokens = await overrideTokens(overrides);
  if (file.kind === "stl-batch" || file.kind === "step") return tokens;
  return [await presetCatalog(), FROM_PROJECT, { plate: plateId, seed: 0, placement: "none", overrides: tokens }];
}

/**
 * The 0-based plate's ticks and the slider's mode for it, read when the Preview
 * shows the plate (`SetTicksValues` after `update_layers_slider_mode`). A plate
 * the session has since left keeps its own.
 */
export async function loadPlateTicks(
  plate: number,
  snapshot?: Pick<AppState, "presetSelection" | "processDraft" | "overrides">,
) {
  const initial = useApp.getState();
  const { plater } = initial;
  if (!plater) {
    useApp.setState({ plateTicks: null, plateTicksError: undefined });
    return;
  }
  const presetSelection = snapshot?.presetSelection ?? initial.presetSelection;
  const processDraft = snapshot?.processDraft ?? initial.processDraft;
  const overrides = snapshot?.overrides ?? initial.overrides;
  const isCurrent = () => {
    const state = useApp.getState();
    return (
      state.plater === plater &&
      state.currentPlate === plate &&
      state.file === initial.file &&
      state.scene === initial.scene &&
      state.presetSelection === presetSelection &&
      state.processDraft === processDraft &&
      state.overrides === overrides
    );
  };
  if (!isCurrent()) return;
  useApp.setState({ plateTicksError: undefined });
  try {
    const settings = await plateTickSettings(plate, presetSelection, processDraft, overrides);
    if (!isCurrent()) return;
    let plateTicks = await plater.plateTicks(plate, settings);
    if (!isCurrent()) return;
    const cleaned =
      plateTicks.spiralVase || plateTicks.sequential
        ? []
        : plateTicks.canChangeColour
          ? plateTicks.ticks
          : plateTicks.ticks.filter((tick) => tick.type !== "ToolChange");
    if (cleaned.length !== plateTicks.ticks.length) {
      // SetTicksValues cleans loaded ticks and posts a default (Unknown) tick change event
      // (IMSlider.cpp:294-318), which keeps the plate's slice.
      await plater.setPlateTicks(plate, { mode: plateTicks.mode, ticks: cleaned }, "Unknown");
      if (!isCurrent()) return;
      plateTicks = await plater.plateTicks(plate, settings);
      if (!isCurrent()) return;
    }
    useApp.setState({ plateTicks, plateTicksError: undefined });
  } catch (error) {
    if (isCurrent()) useApp.setState({ plateTicksError: error instanceof Error ? error.message : String(error) });
  }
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
async function commitTicks(zs: Float32Array, ticks: readonly LayerTick[], eventType: TickType) {
  const { plater, currentPlate, plateTicks } = useApp.getState();
  if (!plater || !plateTicks) return;
  const committed = tickMarkers(ticks, zs).map(({ layer, tick }) => ({ ...tick, printZ: zs[layer] }));
  await plater.setPlateTicks(currentPlate, { mode: plateTicks.mode, ticks: committed }, eventType);
  if (useApp.getState().plater !== plater) return;
  if (eventType === "ToolChange" || eventType === "Custom" || eventType === "Template" || eventType === "PausePrint")
    useApp.setState(droppedCurrentSlice(useApp.getState()));
  await loadPlateTicks(currentPlate);
}

function tickAt(zs: Float32Array, layer: number) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  return tickMarkers(ticks, zs).find((marker) => marker.layer === layer);
}

function defaultExtruder() {
  const only = useApp.getState().plateTicks?.onlyExtruder ?? -1;
  return only > 0 ? only : 1;
}

/** Adds a tick, replacing/switching the one at the layer as `add_code_as_tick` does (IMSlider.cpp:424-449). */
export async function addCodeAsTick(
  zs: Float32Array,
  layer: number,
  type: TickType,
  options: { extruder?: number; color?: string; extra?: string } = {},
) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const existing = tickAt(zs, layer);
  if (existing && type !== "ToolChange" && type !== "ColorChange" && type !== "Custom") return;
  const working = existing ? ticks.filter((tick) => tick !== existing.tick) : ticks;
  const extruder = options.extruder ?? defaultExtruder();
  const added: LayerTick = {
    printZ: zs[layer],
    type,
    extruder,
    color: options.color ?? "",
    extra: options.extra ?? "",
  };
  await commitTicks(zs, [...working, added], type);
}

/** "Filament N" of the slider's add menu (`add_tick`/`get_color_for_tick`, TickCode.cpp:102-127). */
export async function addFilamentChange(zs: Float32Array, layer: number, filament: number, colour: string) {
  await addCodeAsTick(zs, layer, "ToolChange", { extruder: filament, color: colour });
}

export async function deleteTick(zs: Float32Array, layer: number) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const marker = tickAt(zs, layer);
  if (!marker) return;
  const kept = ticks.filter((tick) => tick !== marker.tick);
  await commitTicks(zs, kept, marker.tick.type);
}

/** The edit menu's Change Filament row (`switch_code_for_tick`, TickCode.cpp:176-190). */
export async function switchFilamentChange(zs: Float32Array, layer: number, filament: number, colour: string) {
  const marker = tickAt(zs, layer);
  if (!marker) return;
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const switched: LayerTick = { ...marker.tick, type: "ToolChange", extruder: filament, color: colour };
  await commitTicks(
    zs,
    ticks.map((tick) => (tick === marker.tick ? switched : tick)),
    "ToolChange",
  );
}

/** `add_custom_gcode` (IMSlider.cpp:411-422): replaces any tick at the layer with Custom. */
export async function addCustomGcode(zs: Float32Array, layer: number, extra: string) {
  const ticks = useApp.getState().plateTicks?.ticks ?? [];
  const existing = tickAt(zs, layer);
  const kept = existing ? ticks.filter((tick) => tick !== existing.tick) : ticks;
  const added: LayerTick = { printZ: zs[layer], type: "Custom", extruder: defaultExtruder(), color: "", extra };
  await commitTicks(zs, [...kept, added], "Custom");
}
