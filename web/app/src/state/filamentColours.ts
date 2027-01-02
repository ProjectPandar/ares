/**
 * Filament slot colours: the picker's value, the swatch drawing and the colour edit. See
 * docs/architecture/web-slot-colour-picker.md.
 */
import type { FilamentSlots, ProjectSettings } from "@ares-slicer/wasm";
import type { CSSProperties } from "react";
import { commitSlotEdit } from "./flushingVolumes";
import { currentPreferences } from "./preferenceActions";
import { projectFilamentState } from "./presetPersistence";
import type { PresetSelection } from "./store";

/** `FilamentColorPickerValue` (PresetComboBoxes.cpp:90-104). */
export interface SlotColours {
  primary: string;
  colours: string[];
  gradient: boolean;
  /** A mixed gradient slot's bottom-to-top bands (`mixed_gradient_ramp`). */
  ramp?: string[];
}

/** Each slot's colours, from the same palette as `filamentPalette`. */
export function slotColours(
  selection: PresetSelection | null,
  settings: ProjectSettings | null,
  view?: FilamentSlots,
): SlotColours[] {
  if (view?.edited)
    return view.slots.map(({ colour, colours, gradient, gradientRamp }) => ({
      primary: colour,
      colours,
      gradient,
      ramp: gradientRamp,
    }));
  const project = selection?.filamentProject ?? projectFilamentState(settings);
  return (project.filament_colour ?? []).map((primary, index) => {
    const colours = (project.filament_multi_colour?.[index] ?? "").split(/\s+/).filter(Boolean);
    if (colours.length === 0 && primary) colours.push(primary);
    return {
      primary,
      colours,
      gradient: colours.length > 1 && project.filament_colour_type?.[index] === "0",
      ramp: view?.slots[index]?.gradientRamp,
    };
  });
}

/** The number ink on a ramp swatch (`Plater.cpp:4556`): the middle band's luminance picks dark or white. */
function rampInk(ramp: string[]): string {
  const hex = ramp[Math.floor(ramp.length / 2)] ?? ramp[0] ?? "";
  const match = /^#([0-9a-f]{6})/i.exec(hex);
  if (!match) return "#FFFFFF";
  const [r, g, b] = [0, 2, 4].map((at) => Number.parseInt(match[1]!.slice(at, at + 2), 16));
  const luminance = (0.299 * r! + 0.587 * g! + 0.114 * b!) / 255;
  return luminance > 0.5 ? "#323A3D" : "#FFFFFF";
}

/**
 * The swatch of `get_extruder_color_icons` (wxExtensions.cpp:572-603): one colour plain, a gradient as a
 * gradient, and other multi-colour slots as equal bars.
 */
export function swatchStyle(slot: SlotColours | undefined): CSSProperties {
  if (slot?.ramp && slot.ramp.length > 1)
    return { background: `linear-gradient(to top, ${slot.ramp.join(", ")})`, color: rampInk(slot.ramp) };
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
    await commitSlotEdit({ kind: "colour_keep_flush", slot, colours, gradient });
  else await commitSlotEdit({ kind: "colour", slot, colours, gradient });
}
