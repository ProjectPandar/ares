import type { RequestBody } from "./protocol.js";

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
}

export interface FilamentCreateInput {
  vendor: string;
  custom_vendor: boolean;
  filament_type: string;
  serial: string;
  has_selection: boolean;
}

export interface FilamentCreatePlan {
  vendor: string;
  filament_type: string;
  serial: string;
  preset_name: string;
  alias_exists: boolean;
}

export interface PrinterPresetRow {
  printer: string;
  preset: string;
}

export interface FilamentBaseChoice {
  label: string;
  filament_id: string;
  printers: PrinterPresetRow[];
}

export interface PrinterFilamentChoice {
  printer: string;
  presets: string[];
}

export interface FilamentCreateChoices {
  types: string[];
  base: FilamentBaseChoice[];
  by_printer: PrinterFilamentChoice[];
}

export interface FilamentCloneSource {
  preset: string;
  compatible_printer: string;
}

export interface CloneFilamentPresetsRequest {
  sources: FilamentCloneSource[];
  name: string;
  filament_id: string;
  vendor: string;
  filament_type: string;
  force_rewritten?: boolean;
}

export interface GeneratedPreset {
  kind: "process" | "machine" | "filament";
  name: string;
  document: Record<string, unknown>;
}

export interface ClonePresetsResult {
  presets: GeneratedPreset[];
  failures: string[];
}
