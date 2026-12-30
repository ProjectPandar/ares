/**
 * Filament slot colours: the picker's value, the swatch drawing and the colour edit. See
 * docs/architecture/web-slot-colour-picker.md.
 */
import type { FilamentSlots, ProjectSettings } from "@ares-slicer/wasm";
import type { CSSProperties } from "react";
import { editFilamentSlots } from "./filamentAssignment";
import { rememberSlotEdit } from "./flushingVolumes";
import { currentPreferences } from "./preferenceActions";
import { projectFilamentState } from "./presetPersistence";
import type { PresetSelection } from "./store";

/** `FilamentColorPickerValue` (PresetComboBoxes.cpp:90-104). */
export interface SlotColours {
  primary: string;
  colours: string[];
  gradient: boolean;
}

/** Each slot's colours, from the same palette as `filamentPalette`. */
export function slotColours(
  selection: PresetSelection | null,
  settings: ProjectSettings | null,
  view?: FilamentSlots,
): SlotColours[] {
  if (view?.edited) return view.slots.map(({ colour, colours, gradient }) => ({ primary: colour, colours, gradient }));
  const project = selection?.filamentProject ?? projectFilamentState(settings);
  return (project.filament_colour ?? []).map((primary, index) => {
    const colours = (project.filament_multi_colour?.[index] ?? "").split(/\s+/).filter(Boolean);
    if (colours.length === 0 && primary) colours.push(primary);
    return { primary, colours, gradient: colours.length > 1 && project.filament_colour_type?.[index] === "0" };
  });
}

/**
 * The swatch of `get_extruder_color_icons` (wxExtensions.cpp:572-603): one colour plain, a gradient as a
 * gradient, and other multi-colour slots as equal bars.
 */
export function swatchStyle(slot: SlotColours | undefined): CSSProperties {
  if (!slot || slot.colours.length <= 1) return { background: slot?.primary || "#888" };
  if (slot.gradient) return { background: `linear-gradient(to right, ${slot.colours.join(", ")})` };
  const width = 100 / slot.colours.length;
  const bars = slot.colours.map((colour, index) => `${colour} ${index * width}% ${(index + 1) * width}%`);
  return { background: `linear-gradient(to right, ${bars.join(", ")})` };
}

/**
 * `sync_colour_config` (PresetComboBoxes.cpp:1629-1663) through the session's slot edit, which also recomputes
 * the slot's flush transitions. `export_selections` then stores the session's colour keys and the recomputed flush
 * keys verbatim (Plater.cpp:7020): only the edited slot's values change.
 */
export async function recolourSlot(slot: number, colours: string[], gradient: boolean) {
  if (currentPreferences().autoCalculateFlush === "disabled")
    await editFilamentSlots({ kind: "colour_keep_flush", slot, colours, gradient });
  else await editFilamentSlots({ kind: "colour", slot, colours, gradient });
  await rememberSlotEdit();
}
