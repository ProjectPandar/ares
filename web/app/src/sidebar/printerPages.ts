import type { OptionMap } from "@ares-slicer/wasm";
import type { LayoutGroup, LayoutPage } from "./layoutTypes";
import { PRINTER_PAGES } from "./presetLayout";

// Tab.cpp:4930-4931 `is_marlin_flavor`, by `GCodeFlavor` serialization (PrintConfig.cpp:164-168).
const MARLIN_FLAVORS = new Set(["marlin", "marlin2", "klipper", "reprapfirmware", "repetier"]);

const atExtruder = (groups: LayoutGroup[], index: number): LayoutGroup[] =>
  groups.map((group) => ({
    ...group,
    rows: group.rows.map((row) => (row.kind === "option" ? { ...row, index } : row)),
  }));

/**
 * TabPrinter page order after build_unregular_pages (Tab.cpp:4927-5080): "Motion ability"
 * only for Marlin-like flavours, "Multimaterial" in front of one page per extruder.
 */
export function printerPages(values: OptionMap): LayoutPage[] {
  const [basic, gcode, multimaterial, extruder, motion, notes] = PRINTER_PAGES;
  const nozzles = values.nozzle_diameter;
  const count = Array.isArray(nozzles) ? nozzles.length : 1;
  const extruders = Array.from({ length: count }, (_, index) => ({
    ...extruder,
    title: count > 1 ? `Extruder ${index + 1}` : extruder.title,
    groups: atExtruder(extruder.groups, index),
    extruder: index,
  }));
  return MARLIN_FLAVORS.has(String(values.gcode_flavor))
    ? [basic, gcode, multimaterial, ...extruders, motion, notes]
    : [basic, multimaterial, ...extruders, gcode, notes];
}
