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
  vendors: string[];
  blocked_keys: number[];
  types: string[];
  base: FilamentBaseChoice[];
  by_printer: PrinterFilamentChoice[];
}
export interface FilamentCloneRow {
  preset: string;
  compatible_printer: string;
  decision: "ask" | "force" | "skip";
}
export interface CloneFilamentPresetsRequest {
  rows: FilamentCloneRow[];
  name: string;
  filament_id: string;
  vendor: string;
  filament_type: string;
}
export interface FilamentCloneRowResult {
  preset: string;
  compatible_printer: string;
  name: string;
  document: Record<string, unknown> | null;
  taken: string | null;
  skipped: boolean;
}
export interface CloneFilamentPresetsResult {
  rows: FilamentCloneRowResult[];
}
export interface CustomFilament {
  name: string;
  id: string;
}

export interface PrinterCreateOptions {
  vendors: string[];
  models: [string, string[]][];
  nozzles: string[];
  bed_x: string;
  bed_y: string;
  origin_x: string;
  origin_y: string;
  max_height: string;
}
export interface PrinterCreateChoice {
  name: string;
  model: string;
  variant: string;
  nozzles: string[];
  root: boolean;
  template_allowed: boolean;
  default_template: boolean;
}
export interface PrinterCreateChoices {
  printers: PrinterCreateChoice[];
  nozzle_models: string[];
  template_filaments: string[];
  template_processes: string[];
}
export interface PrinterCreateInput {
  create_nozzle: boolean;
  vendor: string;
  model: string;
  source_printer: string;
  nozzle: string;
  bed_x: string;
  bed_y: string;
  origin_x: string;
  origin_y: string;
  max_height: string;
  bed_custom_model?: string;
  bed_custom_texture?: string;
}
export interface PrinterCreatePlan {
  model_name: string;
  nozzle: string;
  printer_name: string;
  nozzle_diameter: number;
  source_printer: string;
  printable_area: string[] | null;
  printable_height: number | null;
  system_preset: { message: string; preset: string } | null;
}
export interface CreatePrinterPresetsRequest {
  input: PrinterCreateInput;
  base_printer?: string;
  filament_sources: string[];
  process_sources: string[];
  process_template: boolean;
  force_rewritten: boolean;
  force_filament?: boolean;
  force_process?: boolean;
  timestamp: string;
}
export interface GeneratedPreset {
  kind: "process" | "machine" | "filament";
  name: string;
  document: Record<string, unknown>;
}
export interface ClonePresetsResult {
  presets: GeneratedPreset[];
  filament_failures: string[];
  process_failures: string[];
  printer_failures: string[];
}

export interface PrinterPage2Model {
  label: string;
  preset: string;
}
export interface PrinterPage2Choices {
  vendors: string[];
  models: PrinterPage2Model[];
}
export interface PrinterPage2Presets {
  filaments: string[];
  processes: string[];
}
