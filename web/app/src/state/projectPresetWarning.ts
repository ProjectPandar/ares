import type { ProjectPresetWarning } from "@ares-slicer/wasm";
import { useApp } from "./store";

type Pending = { resolve: (dontShow: boolean) => void };
let pending: Pending | null = null;

/** `MessageDialog` in `Plater::load_files` (`Plater.cpp:9595-9622`); resolves after OK or close. */
export function askProjectPresetWarning(warning: ProjectPresetWarning): Promise<boolean> {
  return new Promise((resolve) => {
    pending = { resolve };
    useApp.setState({ projectPresetWarning: warning });
  });
}

export function answerProjectPresetWarning(dontShow: boolean) {
  const current = pending;
  pending = null;
  useApp.setState({ projectPresetWarning: null });
  current?.resolve(dontShow);
}

export function presetWarningText(warning: ProjectPresetWarning): string {
  const lines = warning.names.map((name) => `-${name}`).join("\n");
  return warning.kind === "modified_gcode"
    ? `The 3MF has the following modified G-code in filament or printer presets:\n${lines}\n\nPlease confirm that all modified G-code is safe to prevent any damage to the machine!`
    : `The 3MF has the following customized filament or printer presets:\n${lines}\n\nPlease confirm that the G-code within these presets is safe to prevent any damage to the machine!`;
}

export function presetWarningTitle(warning: ProjectPresetWarning): string {
  return warning.kind === "modified_gcode" ? "Modified G-code" : "Customized Preset";
}
