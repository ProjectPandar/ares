import type { PresetInfo } from "@ares-slicer/wasm";
import { storedConfig } from "../state/persistence";
import { useApp } from "../state/store";

export interface PresetSaveContext {
  printer?: string;
  process?: string;
  installed: string[];
}

export function presetSaveContext(): PresetSaveContext {
  const { presetSelection, installedFilaments } = useApp.getState();
  return {
    printer: presetSelection?.printer,
    process: presetSelection?.process ?? undefined,
    installed: [...installedFilaments],
  };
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
