/**
 * A plate's Plate Settings dialog (Plater::open_platesettings_dialog, Plater.cpp:23189-23260): its first-layer and
 * other-layers filament sequence rows on the plate's own sequences; OK sets them on that plate and drops its slice
 * alone.
 */
import type { PlateFilamentSequences } from "@ares-slicer/wasm";
import { filamentPalette } from "./filamentAssignment";
import { selectPlate } from "./plates";
import { useApp } from "./store";

/** `MIN_LAYER_VALUE` (PlateSettingsDialog.cpp:31). */
export const MIN_LAYER = 2;
/** `MAX_LAYER_VALUE` (PlateSettingsDialog.cpp:32): a range's "End". */
export const END_LAYER = 2147483646;

/** A LayerNumberTextInput: "End", or a number that is empty (-1) until one is committed. */
export interface LayerBound {
  end: boolean;
  number: number;
}

/** One OtherLayersSeqPanel row: its layer inputs and its drag canvas order. */
export interface LayerRange {
  begin: LayerBound;
  end: LayerBound;
  order: number[];
}

/** What the dialog opens on. */
export interface SequenceInput {
  plate: number;
  /** The plate's `plater_name` (`PartPlate::get_plate_name`). */
  name: string;
  /** The swatch colours, one per filament (`get_extruder_colors_from_plater_config`). */
  colours: string[];
  /** A mixed filament greys out both rows (PlateSettingsDialog.cpp:502-524). */
  mixed: boolean;
  /** Customize for a plate with its own first-layer order (Plater.cpp:23202-23206). */
  firstCustom: boolean;
  first: number[];
  /** Customize for a plate with its own other-layers ranges (Plater.cpp:23208-23213). */
  othersCustom: boolean;
  ranges: LayerRange[];
  /** The plate's own bed type, undefined when Same as Global (`Plater.cpp:23267`). */
  bedType?: string;
  /** The plate's own print sequence, undefined when Same as Global (`Plater.cpp:23269`). */
  printSequence?: "by layer" | "by object";
  /** The plate's spiral-vase choice and effective mode (`PlateSettingsDialog.cpp:455-459,629-640`). */
  spiralChoice: "Same as Global" | "Enable" | "Disable";
  spiralEffective: boolean;
  notice: string;
}

/** `LayerNumberTextInput::set_layer_number`: `MAX_LAYER_VALUE` is End. */
export const bound = (number: number): LayerBound => ({ end: number === END_LAYER, number });
/** `get_layer_number`. */
export const layer = ({ end, number }: LayerBound) => (end ? END_LAYER : number);
/** `is_layer_number_valid`. */
export const valid = ({ end, number }: LayerBound) => end || number >= MIN_LAYER;

/** The filaments 1..N, as a new DragCanvas orders them. */
export const naturalOrder = (filaments: number) => Array.from({ length: filaments }, (_, index) => index + 1);

/**
 * `OtherLayersSeqPanel::append_layer`: the panel's first range runs from layer 2 to End, a later one has no begin
 * and ends at End; a synced range's begin is at least 2 (PlateSettingsDialog.cpp:302-330).
 */
export function appendedRange(
  filaments: number,
  first: boolean,
  from?: { begin: number; end: number; order: number[] },
) {
  if (from)
    return {
      begin: bound(Math.max(MIN_LAYER, from.begin)),
      end: bound(Math.min(END_LAYER, from.end)),
      order: [...from.order],
    };
  return { begin: bound(first ? MIN_LAYER : -1), end: bound(END_LAYER), order: naturalOrder(filaments) };
}

/** The plate's icon makes it current, then opens the dialog on its sequences. */
export async function openPlateSequences(plate: number): Promise<SequenceInput> {
  await selectPlate(plate);
  const { presetSelection, scene } = useApp.getState();
  const colours = filamentPalette(presetSelection, scene?.settings ?? null, scene?.filamentSlots);
  const filaments = colours.length;
  const plater = useApp.getState().plater!;
  const { firstLayer, otherLayers } = await plater.plateFilamentSequences(plate);
  const spiral = await plater.plateSpiralMode(plate);
  const ranges = otherLayers.map((range, index) => appendedRange(filaments, index === 0, range));
  return {
    plate,
    name: scene?.plates[plate]?.name ?? "",
    colours,
    mixed: scene?.filamentSlots?.slots.some(({ isMixed }) => isMixed) ?? false,
    firstCustom: firstLayer.length > 0,
    first: firstLayer.length > 0 ? firstLayer : naturalOrder(filaments),
    othersCustom: otherLayers.length > 0,
    // The panel is built with its first range, which an Auto plate keeps (OtherLayersSeqPanel constructor).
    ranges: ranges.length > 0 ? ranges : [appendedRange(filaments, true)],
    bedType: scene?.plates[plate]?.bedType,
    printSequence: scene?.plates[plate]?.printSequence,
    spiralChoice: spiral.choice === "enable" ? "Enable" : spiral.choice === "disable" ? "Disable" : "Same as Global",
    spiralEffective: spiral.effective,
    notice: spiral.notice,
  };
}

/**
 * The dialog's OK (Plater.cpp:23229-23236): a Customize row sets its order, Auto clears it. A change invalidates the
 * plate's slice alone (Print.cpp:551-553, :603-604); it takes no snapshot.
 */
export async function applyPlateSequences(plate: number, sequences: PlateFilamentSequences) {
  const { plater } = useApp.getState();
  if (!plater) return;
  const changed = await plater.setPlateFilamentSequences(plate, sequences);
  if (!changed || useApp.getState().plater !== plater) return;
  useApp.setState(({ plateSlices, slice, currentPlate }) => {
    const kept = { ...plateSlices };
    delete kept[plate];
    const idle = plate === currentPlate && slice.status !== "slicing";
    return { plateSlices: kept, ...(idle ? { slice: { status: "idle" as const } } : {}) };
  });
}
