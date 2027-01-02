/**
 * Pure helpers of FilamentPickerDialog (OrcaSlicer 2.5.5): opening rule, FilamentColor set sorting,
 * initial grid selection and preview labels. Mixed-slot ramps (W41's rampInk/gradientRamp in
 * state/filamentColours.ts) are separate and are not duplicated here.
 */
import type { FilamentColorType, FilamentColourEntry, FilamentColourLibrary } from "@ares-slicer/wasm";
import { parseHex, type Rgba } from "./colourPickerModel";
import type { SlotColours } from "../state/filamentColours";

export interface FilamentColorState {
  colors: string[];
  colorType: FilamentColorType;
}

export interface InitialPickerSelection {
  selectedIndex: number;
  matchedName: string;
}

export interface PickerPreview {
  name: string;
  code: string;
  colors: string[];
  gradient: boolean;
}

export const FALLBACK_FILAMENT_ID = "GFA00";

/** PresetComboBoxes.cpp:925-926. */
export function isOfficialFilamentPreset(name: string): boolean {
  return name.startsWith("Bambu");
}

/**
 * PresetComboBoxes.cpp:930-945 + EncodedFilament.cpp:55-64: a missing preset uses GFA00, an
 * existing one translates its Orca id to the Bambu id and otherwise uses the id directly.
 */
export function officialEntries(
  table: FilamentColourLibrary | null,
  filamentId: string,
  presetPresent: boolean,
): FilamentColourEntry[] | undefined {
  if (!table) return undefined;
  const key = presetPresent ? (table.translate[filamentId] ?? filamentId) : table.fallback;
  const rows = table.ids[key];
  return rows && rows.length > 0 ? rows : undefined;
}

/** EncodedFilament.cpp:181-190: app language, then English, then "Unknown". */
export function entryDisplayName(entry: FilamentColourEntry, language = "en"): string {
  const exact = entry.names[language];
  if (exact) return exact;
  const english = entry.names.en;
  return english !== undefined ? english : "Unknown";
}

/** wxColour::GetAsString(wxC2S_HTML_SYNTAX): upper-case, FF alpha dropped, other alpha kept. */
export function storageColours(colors: readonly string[]): string[] {
  return colors.map((color) => {
    const hex = color.toUpperCase();
    return hex.length === 9 && hex.endsWith("FF") ? hex.slice(0, 7) : hex;
  });
}

/** `get_cur_color_info` (PresetComboBoxes.cpp:1587-1616): sorted FilamentColor set and EndSet type. */
export function slotFilamentColor(value: SlotColours): FilamentColorState {
  const parsed = value.colours.map((color) => parseHex(color)).filter((color): color is Rgba => color !== null);
  parsed.sort(compareRgba);
  const unique: Rgba[] = [];
  for (const color of parsed) {
    if (unique.length === 0 || compareRgba(unique[unique.length - 1], color) !== 0) unique.push(color);
  }
  const colors = unique.map(lowerHex);
  if (unique.length < 2) return { colors, colorType: "single" };
  return { colors, colorType: value.gradient ? "gradient" : "multi" };
}

/** Constructor lookup + CreateColorGrid initial name match (FilamentPickerDialog.cpp:98-100, 440-456). */
export function initialPickerSelection(
  entries: readonly FilamentColourEntry[],
  current: FilamentColorState,
): InitialPickerSelection {
  const matched = entries.find(
    (entry) => entry.colorType === current.colorType && sameColors(entry.colors, current.colors),
  );
  if (!matched) return { selectedIndex: -1, matchedName: "" };
  const matchedName = entryDisplayName(matched);
  if (!matchedName) return { selectedIndex: -1, matchedName };
  const selectedIndex = entries.findIndex((entry) => entryDisplayName(entry) === matchedName);
  return { selectedIndex, matchedName };
}

export function entryPreview(entry: FilamentColourEntry): PickerPreview {
  return {
    name: entryDisplayName(entry),
    code: entry.code,
    colors: entry.colors,
    gradient: entry.colorType === "gradient",
  };
}

/** SetupLabelsContent fallback (FilamentPickerDialog.cpp:339-364). */
export function slotPreview(value: SlotColours, current: FilamentColorState): PickerPreview {
  const name =
    current.colors.length === 0
      ? "Null Color"
      : current.colors.length === 1
        ? storageColours(current.colors)[0]
        : "Multiple Color";
  return {
    name,
    code: "",
    colors: current.colors.length
      ? current.colors
      : value.colours.length
        ? storageColours(value.colours)
        : ["#00000000"],
    gradient: current.colorType === "gradient",
  };
}

function sameColors(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && left.every((color, index) => color === right[index]);
}

function lowerHex(color: Rgba): string {
  return `#${color.map((channel) => channel.toString(16).padStart(2, "0")).join("")}`;
}

function compareRgba(left: Rgba, right: Rgba): number {
  const [lh, ls, lv] = hsv(left);
  const [rh, rs, rv] = hsv(right);
  return lh - rh || ls - rs || lv - rv || left[3] - right[3];
}

/** EncodedFilament.hpp:33-61 wxColourToHSV. */
function hsv(color: Rgba): [number, number, number] {
  const r = color[0] / 255;
  const g = color[1] / 255;
  const b = color[2] / 255;
  const maxc = Math.max(r, g, b);
  const minc = Math.min(r, g, b);
  const delta = maxc - minc;
  let h = 0;
  let s = 0;
  if (delta > 0.00001) {
    if (maxc === r) h = 60 * (((g - b) / delta) % 6);
    else if (maxc === g) h = 60 * ((b - r) / delta + 2);
    else h = 60 * ((r - g) / delta + 4);
    if (h < 0) h += 360;
    s = delta / maxc;
  }
  return [h, s, maxc];
}
