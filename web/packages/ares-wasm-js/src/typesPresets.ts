/** One preset record of an imported file: `type` is derived by the engine, other values are as exported. */
export interface ImportedPreset {
  type: "machine" | "process" | "filament";
  [key: string]: unknown;
}

/** `bundle_structure.json` metadata (`BundleMetadata`). */
export interface PresetBundleMetadata {
  id?: string;
  name?: string;
  version?: string;
  description?: string;
  author?: string;
  imported_time: number;
  updated_time: number;
}

/** `PresetBundle::validate_presets` result for an archive before its project loads. */
export type ProjectPresetWarningKind = "modified_gcode" | "customized_presets";

export interface ProjectPresetWarning {
  kind: ProjectPresetWarningKind;
  names: string[];
}

/** Native archive-load metadata; raw/deferred masks retain every requested bit. */
export interface ThreeMfImportInfo {
  origin: "From_Orca" | "From_BBS" | "From_Prusa" | "From_Other";
  file_version: string;
  config_loaded: Record<string, string>;
  strategy_mask: number;
  deferred_strategy_mask: number;
  effective_strategy: "project" | "geometry";
  message: string | null;
  preset_warning: ProjectPresetWarning | null;
}

/** `parsePresetBundle` result: one entry of the catalog's `imports`. */
export interface ParsedPresetBundle {
  profiles: ImportedPreset[];
  /** Set for `.orca_printer` / `.orca_filament` / `.orca_bundle` archives with `bundle_structure.json`. */
  bundle: PresetBundleMetadata | null;
  /** Validated bed assets of an imported printer bundle, keyed by printer preset name. */
  printer_assets?: Record<string, PrinterAssetFile[]>;
}

export interface PrinterAssetFile {
  option: string;
  name: string;
  /** Base64 payload. */
  bytes: string;
}

export type PresetExportKind =
  "printer_bundle" | "filament_bundle" | "printer_presets" | "filament_presets" | "process_presets";

export interface PresetExportChoices {
  printers: string[];
  filament_names: string[];
  process_printers: string[];
}

export interface PresetExportArchive {
  fileName: string;
  bytes: Uint8Array;
}

export interface PresetExportRequest {
  kind: PresetExportKind;
  selected: string[];
  bedFiles: Record<string, Uint8Array>;
  localTime: string;
}

/** A compatibility condition that failed to evaluate; the preset stays compatible, as upstream. */
export interface PresetDiagnostic {
  /** Kind of the preset whose condition failed. */
  kind: "machine" | "process" | "filament";
  name: string;
  message: string;
}

/**
 * A config value decoded from its `ConfigOption::serialize()` text: bools, numbers (percents
 * without "%"), enum names and strings, `[x, y]` points, `{value, percent}` float-or-percents,
 * arrays for vectors with `null` for a nullable `nil` element.
 */
export type ConfigValue = boolean | number | string | null | { value: number; percent: boolean } | ConfigValue[];

/** `filterCompatiblePresets` result: selectable compatible preset names. */
export interface CompatiblePresets {
  processes: string[];
  filaments: string[];
  diagnostics: PresetDiagnostic[];
  /** Presets left out because their `inherits` parent is not loaded (`Preset.cpp:1685-1691`). */
  missing_parents: MissingParent[];
}

/** `PresetCatalog.printers` entry. */
export interface SelectablePrinter {
  /** Owning vendor id, or "user" for imported printers. */
  vendor: string;
  name: string;
  printer_model: string;
  printer_variant: string;
}

export type PresetKind = "machine" | "process" | "filament";

/** `PresetCatalog.printerModelInfo` result. */
export interface PrinterModelInfo {
  /** Id (index file stem, e.g. `BBL`) of the vendor listing the model (`PresetBundle::get_current_vendor_type`), null when none does. */
  vendor: string | null;
  /** `curr_bed_type` enum values the model does not support (`not_support_bed_type`). */
  not_support_bed_types: string[];
  /** `model_id` of the model with this name (`Preset::get_printer_type`), empty when none. */
  model_id: string;
  /** System filament presets installed for the model by default. */
  default_materials: string[];
  /** `printer_variant`s of the printers of this model (`PresetCollection::diameters_of_selected_printer`). */
  nozzle_diameters: string[];
}

/** One system printer model of the plater printer combo. */
export interface PrinterModel {
  model: string;
}

/** The `AppConfig` vendors section: vendor id → printer model id → installed nozzle variants. */
export type InstalledPrinters = Record<string, Record<string, string[]>>;

/** A setup guide printer model (`GuideFrame::BuildProfileJson`, `m_ProfileJson["model"]`). */
export interface GuideModel {
  /** Vendor id, the vendor index file stem. */
  vendor: string;
  /** Model id, the `printer_model` of its presets. */
  model: string;
  name: string;
  /** Nozzle variants in `nozzle_diameter` order. */
  variants: string[];
  default_materials: string[];
}

/** A setup guide system filament (`m_ProfileJson["filament"]`). */
export interface GuideFilament {
  name: string;
  vendor: string;
  filament_type: string;
  /** `[printer_model, printer_variant]` of each compatible system printer. */
  models: [string, string][];
}

/** The selected printer `PresetCatalog.similarPrinterPreset` resolves from; it may be a project printer outside the catalog. */
export interface CurrentPrinter {
  name: string;
  printer_variant: string;
}

export interface MissingParent {
  kind: "machine" | "process" | "filament";
  name: string;
  parent: string;
}

/** `parsePresetImport` result: accepted bundles and the native imported-file count. */
export interface PresetImportResult {
  imported: number;
  bundles: ParsedPresetBundle[];
  accepted: number[];
}
