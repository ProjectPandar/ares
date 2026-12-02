/**
 * The colour picker's pure helpers, ported from OrcaSlicer's
 * resources/web/dialog/ColorPickerDialog/colorpicker-model.js, and the filament value helpers of
 * src/slic3r/GUI/ColorPickerDialog.cpp:276-313. A colour is `[r, g, b, a]` bytes.
 */
export type Rgba = [number, number, number, number];
export type Mode = "solid" | "gradient";
export interface Selection {
  type: Mode;
  colors: string[];
}
export interface PickerState {
  mode: Mode;
  active: number;
  solid: Rgba;
  gradient: Rgba[] | null;
}
/** The stored filament value (`FilamentColorPickerValue`). */
export interface FilamentValue {
  primary: string;
  colours: string[];
  gradient: boolean;
}

/** ColorPickerDialog.hpp:23-44: a filament picker allows gradients of up to 7 colours, and alpha. */
export const MAX_GRADIENT_COLORS = 7;
const NEW_GRADIENT_HUE_SHIFT = 75;

export function parseHex(hex: string): Rgba | null {
  if (!/^#[0-9a-f]{6}([0-9a-f]{2})?$/i.test(hex)) return null;
  return [1, 3, 5, 7].map((offset) =>
    offset === 7 && hex.length === 7 ? 255 : parseInt(hex.slice(offset, offset + 2), 16),
  ) as Rgba;
}

export function toHex(color: readonly number[]) {
  return `#${color.map((byte) => Math.round(byte).toString(16).padStart(2, "0")).join("")}`.toUpperCase();
}

function normalizeSelection(value: Selection, allowGradient: boolean): Selection | null {
  if (value.type === "gradient" && !allowGradient) return null;
  const count = value.colors.length;
  if (value.type === "solid" ? count !== 1 : count < 2 || count > MAX_GRADIENT_COLORS) return null;
  const colors = value.colors.map(parseHex);
  if (colors.some((color) => color === null)) return null;
  return { type: value.type, colors: (colors as Rgba[]).map(toHex) };
}

export function rgbToHsl(r: number, g: number, b: number): [number, number, number] {
  r /= 255;
  g /= 255;
  b /= 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const delta = max - min;
  let h = 0;
  let s = 0;
  const l = (max + min) / 2;
  if (delta) {
    s = delta / (1 - Math.abs(2 * l - 1));
    if (max === r) h = ((g - b) / delta + (g < b ? 6 : 0)) / 6;
    else if (max === g) h = ((b - r) / delta + 2) / 6;
    else h = ((r - g) / delta + 4) / 6;
  }
  return [h * 360, s * 100, l * 100];
}

export function hslToRgb(h: number, s: number, l: number): [number, number, number] {
  h = (((h % 360) + 360) % 360) / 60;
  s /= 100;
  l /= 100;
  const c = (1 - Math.abs(2 * l - 1)) * s;
  const x = c * (1 - Math.abs((h % 2) - 1));
  const m = l - c / 2;
  const sectors = [
    [c, x, 0],
    [x, c, 0],
    [0, c, x],
    [0, x, c],
    [x, 0, c],
    [c, 0, x],
  ];
  return sectors[Math.floor(h)].map((channel) => Math.round((channel + m) * 255)) as [number, number, number];
}

function contrastColor(color: Rgba, degrees: number): Rgba {
  const amount = Math.abs(degrees) / 180;
  const [h, s, l] = rgbToHsl(color[0], color[1], color[2]);
  const grey = s < 10;
  const target = grey ? (l < 50 ? 100 : 0) : 100 - l;
  return [...hslToRgb(h + degrees, grey ? 0 : s, l + (target - l) * amount), color[3]];
}

export function createState(selection: Selection): PickerState {
  const state: PickerState = { mode: "solid", active: 0, solid: [128, 128, 128, 255], gradient: null };
  const colors = selection.colors.map((color) => parseHex(color)!);
  state.mode = selection.type;
  if (state.mode === "solid") state.solid = colors[0];
  else state.gradient = colors;
  return state;
}

export function activeColor(state: PickerState): Rgba {
  return state.mode === "solid" ? state.solid : state.gradient![state.active];
}

export function setMode(state: PickerState, mode: Mode) {
  // A new gradient starts at the current solid color and ends at its contrast color.
  if (mode === "gradient" && !state.gradient)
    state.gradient = [[...state.solid], contrastColor(state.solid, NEW_GRADIENT_HUE_SHIFT)];
  state.mode = mode;
}

export function addGradientColor(state: PickerState) {
  if (state.mode !== "gradient" || state.gradient!.length >= MAX_GRADIENT_COLORS) return;
  state.gradient!.splice(state.active + 1, 0, contrastColor(state.gradient![state.active], NEW_GRADIENT_HUE_SHIFT));
  state.active += 1;
}

export function removeGradientColor(state: PickerState) {
  if (state.mode !== "gradient" || state.gradient!.length <= 2) return;
  state.gradient!.splice(state.active, 1);
  state.active = Math.min(state.active, state.gradient!.length - 1);
}

export function setRgb(state: PickerState, rgb: readonly number[]) {
  if (rgb.length !== 3 || rgb.some((v) => !Number.isFinite(v) || v < 0 || v > 255)) return false;
  const color = activeColor(state);
  rgb.forEach((v, i) => (color[i] = Math.round(v)));
  return true;
}

export function setAlphaPercent(state: PickerState, value: number) {
  if (!Number.isFinite(value) || value < 0 || value > 100) return false;
  activeColor(state)[3] = Math.round((value * 255) / 100);
  return true;
}

export function setHex(state: PickerState, hex: string) {
  const color = parseHex(hex);
  if (!color) return false;
  if (hex.length === 7) color[3] = activeColor(state)[3];
  if (state.mode === "solid") state.solid = color;
  else state.gradient![state.active] = color;
  return true;
}

export function exportSelection(state: PickerState): Selection {
  const colors = state.mode === "solid" ? [state.solid] : state.gradient!;
  return { type: state.mode, colors: colors.map(toHex) };
}

export function selectionBackground(value: Selection) {
  return value.type === "gradient"
    ? `linear-gradient(to right, ${value.colors.join(", ")})`
    : `linear-gradient(${value.colors[0]}, ${value.colors[0]})`;
}

/** `filament_color_picker_selection`: the stored value as a selection, or null when it cannot be one. */
export function pickerSelection(value: FilamentValue) {
  return normalizeSelection({ type: value.gradient ? "gradient" : "solid", colors: value.colours }, true);
}

/** `filament_color_picker_initial`: the selection, the first colour, the primary colour, or black. */
export function pickerInitial(value: FilamentValue): Selection {
  return (
    pickerSelection(value) ??
    (value.colours.length ? normalizeSelection({ type: "solid", colors: [value.colours[0]] }, false) : null) ??
    normalizeSelection({ type: "solid", colors: [value.primary] }, false) ?? { type: "solid", colors: ["#000000FF"] }
  );
}

/** `filament_color_picker_changed`: the encoded `#RRGGBBAA` bytes differ. */
export function pickerChanged(initial: Selection, result: Selection) {
  return JSON.stringify(normalizeSelection(initial, true)) !== JSON.stringify(normalizeSelection(result, true));
}

/** `filament_color_picker_result`: upper-case hex, with an opaque colour as `#RRGGBB`. */
export function pickerResult(selection: Selection) {
  return {
    gradient: selection.type === "gradient",
    colours: selection.colors.map((hex) => (hex.slice(7, 9) === "FF" ? hex.slice(0, 7) : hex)),
  };
}
