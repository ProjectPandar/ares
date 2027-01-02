import { slicer } from "./slicer";
import { useApp } from "./store";

/** The 16 option rows whose OptionsGroup has an `edit_custom_gcode` callback (Tab.cpp:3522-3531, 5036-5067, 5705-5834). */
export const EDIT_GCODE_TITLES: Readonly<Record<string, string>> = {
  process_change_extrusion_role_gcode: "Change extrusion role G-code",
  filament_start_gcode: "Filament start G-code",
  filament_change_extrusion_role_gcode: "Change extrusion role G-code",
  filament_end_gcode: "Filament end G-code",
  file_start_gcode: "File header G-code",
  machine_start_gcode: "Machine start G-code",
  machine_end_gcode: "Machine end G-code",
  printing_by_object_gcode: "Printing by object G-code",
  before_layer_change_gcode: "Before layer change G-code",
  layer_change_gcode: "Layer change G-code",
  time_lapse_gcode: "Timelapse G-code",
  wrapping_detection_gcode: "Clumping Detection G-code",
  change_filament_gcode: "Change filament G-code",
  change_extrusion_role_gcode: "Change extrusion role G-code",
  machine_pause_gcode: "Pause G-code",
  template_custom_gcode: "Template Custom G-code",
};

export interface EditGcodePrompt {
  key: string;
  title: string;
  value: string;
  onSave: (value: string) => void;
}

export interface GcodeWarning {
  title: string;
  message: string;
}

export function editGcodeTitle(key: string): string | undefined {
  return EDIT_GCODE_TITLES[key];
}

export function openEditGcode(prompt: EditGcodePrompt) {
  useApp.setState({ editGcode: prompt });
}

/** `Tab::validate_custom_gcode` (`Tab.cpp:4401-4420`): ask the core for the reserved keyword warning. */
export async function warnReservedGcode(title: string, gcode: string) {
  const isBbl = useApp.getState().printerPanel?.bbl ?? false;
  const warning = await slicer.customGcodeWarning(title, gcode, isBbl);
  if (warning) useApp.setState({ gcodeWarning: warning });
}

/** The in-place field commit path validates the new G-code when the option has an edit callback. */
export function notifyGcodeWrite(key: string, value: unknown) {
  if (typeof value !== "string") return;
  const title = editGcodeTitle(key);
  if (title) void warnReservedGcode(title, value);
}
