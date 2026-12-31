import type { RequestBody } from "./protocol.js";
import type { OptionMap } from "./types.js";

export type Call = (body: RequestBody) => Promise<unknown>;

/** `SavePresetDialog.cpp:202-293` name validation result. */
export interface PresetNameCheck {
  status: "valid" | "warning" | "invalid";
  message: string;
  overwrite: boolean;
  project_embedded: boolean;
}

export interface PresetSaveOptions {
  overwrite?: boolean;
  detach?: boolean;
  save_to_project?: boolean;
  active_printer?: string;
  active_process?: string;
  installed_filaments?: string[];
}

export interface PresetInfo {
  system: boolean;
  project_embedded: boolean;
  default: boolean;
  inherits: string;
  alias: string;
  from_bundle: boolean;
  base: string;
}

export type PresetUnsavedAction = "transfer" | "discard" | "save";
export interface RowVariant {
  name: string;
  extruder_id: number | null;
  several_on_extruder: boolean;
  ambiguous: boolean;
}
export interface PresetChangeRow {
  key: string;
  old: unknown;
  new: unknown;
  variant: RowVariant | null;
}
export interface PresetCompare {
  rows: PresetChangeRow[];
  message: string | null;
  different: boolean;
}
export interface PresetTransferResult {
  rows: PresetChangeRow[];
  transferable: boolean;
  no_transfer_variant: boolean;
  dropped_variant_options: string[];
  config: OptionMap;
}
export interface ProjectPresetPrompt {
  title: string;
  header: string;
  actions: PresetUnsavedAction[];
  remember: boolean;
}
