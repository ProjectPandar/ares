import type { PresetInfo } from "@ares-slicer/wasm";
import { storedConfig } from "../state/persistence";
import { useApp } from "../state/store";

export interface PresetSaveContext {
  printer?: string;
  process?: string;
  installed: string[];
}

export function presetSaveContext(): PresetSaveContext {
  const state = useApp.getState();
  const settings = state.scene?.settings;
  const projectPrinter = settings?.printer?.printer_settings_id;
  const projectProcess = settings?.process?.print_settings_id;
  const printer = state.presetSelection?.printer ?? (typeof projectPrinter === "string" ? projectPrinter : undefined);
  const process = state.presetSelection?.process ?? (typeof projectProcess === "string" ? projectProcess : undefined);
  return { printer, process, installed: [...state.installedFilaments] };
}

export function presetNameContext(): string {
  return JSON.stringify(presetSaveContext());
}

export function initialSaveName(source: string, info: PresetInfo): string {
  if (info.default) return "Untitled";
  if (info.system) return `${source} - Copy`;
  return info.from_bundle && info.alias ? info.alias : source;
}

export function saveParent(source: string, info: PresetInfo): string {
  return info.system ? source : info.inherits;
}

export function developerMode(): boolean {
  return storedConfig.developerMode === true;
}
