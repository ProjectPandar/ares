import type { OptionValue } from "@ares-slicer/wasm";
import type { AppState } from "./store";

/** `preset_bundle->prints.get_edited_preset().config.opt(key)`: the chosen preset, or the opened project's process, with its unsaved edits. */
export function editedProcessValue(state: AppState, key: string): OptionValue | undefined {
  const { presetSelection, processBaseValues, processDraft, overrides, scene, typedSettings } = state;
  type Opt = OptionValue | undefined;
  if (presetSelection?.process) {
    const base = (processBaseValues?.process === presetSelection.process ? processBaseValues.values : undefined) as
      Record<string, Opt> | undefined;
    return (processDraft[key] ?? base?.[key]) as Opt;
  }
  const settings = scene?.settings;
  return (overrides[key] ??
    typedSettings?.process[key] ??
    settings?.process[key] ??
    typedSettings?.project[key] ??
    settings?.project[key]) as Opt;
}
