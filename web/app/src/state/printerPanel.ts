import type { ConfigOptionDef, ConfigOverrides, OptionMap, PrinterModelInfo, PurgeModeState } from "@ares-slicer/wasm";
import { firstString, stringList } from "../sidebar/options";

/** The printer values the plater printer panel reads (Sidebar::update_presets, Plater.cpp:2568-2715). */
export interface PrinterPanel {
  printerModel: string;
  printerVariant: string;
  /** `PresetBundle::printer_preset_variant`: a user preset's changed nozzle diameter. */
  ownVariant: string;
  nozzleDiameters: string[];
  supportMultiBedTypes: boolean;
  /** The sidebar Purge mode button and its Fast dialog (Tab.cpp:6491–6510). */
  purgeMode: Pick<PurgeModeState, "show" | "options">;
  defaultBedType: string;
  extruderTypes: string[];
  extruderVariants: string[];
  defaultNozzleVolumeTypes: string[];
  /** The printer model's data in the catalog. */
  info: PrinterModelInfo;
  /** `PresetBundle::is_bbl_vendor` (PresetBundle.hpp:260, PresetBundle.cpp:612-640). */
  bbl: boolean;
  /** `belt_printer`: the Calibration menu shows the Test model picker only on belts. */
  beltPrinter: boolean;
  /** The selected printer's rule/panel key values; undefined for the project's own printer. */
  options?: OptionMap;
}

/** Keys of a printer preset `printerPanel` reads. */
export const PANEL_KEYS = [
  "printer_model",
  "printer_variant",
  "nozzle_diameter",
  "support_multi_bed_types",
  "support_fast_purge_mode",
  "extruder_max_nozzle_count",
  "default_bed_type",
  "extruder_type",
  "extruder_variant_list",
  "default_nozzle_volume_type",
];
export function printerPanel(
  values: OptionMap,
  info: PrinterModelInfo,
  bbl: boolean,
  defaultBedType: string,
  purgeMode: PrinterPanel["purgeMode"],
): PrinterPanel {
  return {
    printerModel: firstString(values, "printer_model") ?? "",
    printerVariant: firstString(values, "printer_variant") ?? "",
    ownVariant: firstString(values, "printer_variant") ?? "",
    nozzleDiameters: stringList(values, "nozzle_diameter"),
    supportMultiBedTypes: ["1", "true"].includes(firstString(values, "support_multi_bed_types") ?? ""),
    defaultBedType,
    purgeMode,
    extruderTypes: stringList(values, "extruder_type"),
    extruderVariants: stringList(values, "extruder_variant_list"),
    defaultNozzleVolumeTypes: stringList(values, "default_nozzle_volume_type"),
    info,
    bbl,
    beltPrinter: ["1", "true"].includes(firstString(values, "belt_printer") ?? ""),
  };
}

/** Plate combo visibility, independent from bed initialization (Plater.cpp:3876–3908). */
export const showsBedTypes = (panel: PrinterPanel) => panel.bbl || panel.supportMultiBedTypes;

export interface BedTypeOption {
  value: string;
  label: string;
}

/**
 * Sidebar::reset_bed_type_combox_choices (Plater.cpp:2793-2835): the `curr_bed_type` labels
 * without the model's `not_support_bed_types`, which name labels.
 */
export function bedTypeOptions(def: ConfigOptionDef, panel: PrinterPanel): BedTypeOption[] {
  const unsupported = panel.info.not_support_bed_types;
  return def.enum_values
    .map((value, index) => ({ value, label: def.enum_labels[index] ?? value }))
    .filter(({ label }) => !unsupported.includes(label));
}

/** Sidebar::set_bed_type_accord_combox (Plater.cpp:2778-2786): the bed type if listed, else the first. */
export function accordBedType(options: BedTypeOption[], bedType: string): string {
  return options.some(({ value }) => value === bedType) ? bedType : options[0].value;
}

/** get_diameter_string (Plater.cpp:230-240): two decimals without trailing zeros, keeping one. */
export function diameterString(diameter: string): string {
  const text = Number(diameter).toFixed(2).replace(/0+$/, "");
  return text.endsWith(".") ? `${text}0` : text;
}

/**
 * update_extruder_diameter (Plater.cpp:4075-4100): retain a listed variant while its numeric
 * prefix matches the tool's diameter; otherwise select that diameter and include it in the list.
 */
export function nozzleOptions(panel: PrinterPanel, extruder: number): { options: string[]; selected: string } {
  const options = [...panel.info.nozzle_diameters];
  const diameter = panel.nozzleDiameters[extruder] === undefined ? "" : diameterString(panel.nozzleDiameters[extruder]);
  const prefix = panel.ownVariant.match(/^[0-9.]*/)![0];
  const keepVariant = prefix === diameter && options.includes(panel.ownVariant);
  const selected = keepVariant ? panel.ownVariant : diameter;
  if ((options[0] ?? "") === "" && diameter !== "") options[0] = diameter;
  if (diameter !== "" && !options.includes(diameter)) options.push(diameter);
  return { options: options.filter((option) => option !== ""), selected };
}

export interface PrinterOptionSource {
  printerDraft: ConfigOverrides;
  overrides: ConfigOverrides;
  printerPanel: PrinterPanel | null;
  scene: { settings: { printer: OptionMap; project: OptionMap } | null } | null;
}

/** The edited printer value (draft override, then stored/project values). */
export function editedPrinterOption(source: PrinterOptionSource, key: string): string | undefined {
  const draft = firstString(source.printerDraft as OptionMap, key);
  if (draft !== undefined) return draft;
  return (
    firstString(source.printerPanel?.options, key) ??
    firstString(source.scene?.settings?.printer, key) ??
    firstString(source.scene?.settings?.project, key) ??
    firstString(source.overrides as OptionMap, key)
  );
}

export function editedPrinterFlag(source: PrinterOptionSource, key: string): boolean {
  return ["1", "true"].includes(editedPrinterOption(source, key) ?? "");
}

export function editedPrinterNumber(source: PrinterOptionSource, key: string): number | undefined {
  const text = editedPrinterOption(source, key);
  if (text === undefined) return undefined;
  const value = Number(text);
  return Number.isFinite(value) ? value : undefined;
}
