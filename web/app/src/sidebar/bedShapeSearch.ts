import type { ConfigOptionDef } from "@ares-slicer/wasm";

/**
 * Printer settings search entries for the bed dialog's hidden options (`Tab.cpp:8786-8790`):
 * TODO 715's `settingsSearchCatalogJson` spreads these into its printer entries. They use the
 * `SettingsSearchEntry` shape of `web/packages/ares-wasm-js/src/settingsSearch.ts`; selecting
 * either opens Basic information and focuses the `printable_area` row (`optionFocusKey`).
 */
export function bedShapeSearchEntries(defs: ReadonlyMap<string, ConfigOptionDef>) {
  return (["bed_custom_texture", "bed_custom_model"] as const).flatMap((key) => {
    const def = defs.get(key);
    if (!def) return [];
    return [
      {
        key,
        kind: "printer" as const,
        label: def.full_label || def.label || key,
        group: "Printable space",
        category: "Basic information",
        line: "Printable area",
        mode: def.mode,
        tooltip: def.tooltip ?? "",
        extruder: false,
      },
    ];
  });
}
