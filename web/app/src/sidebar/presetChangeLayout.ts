import type { ConfigOptionDef, PresetChangeRow, PresetKind } from "@ares-slicer/wasm";
import type { LayoutPage } from "./layoutTypes";
import { FILAMENT_PAGES, PRINTER_PAGES } from "./presetLayout";
import { PROCESS_PAGES } from "./processLayout";

interface Placement {
  page: string;
  group: string;
  order: number;
  layoutLabel?: string;
}

const cache = new Map<PresetKind, Map<string, Placement>>();

const pagesFor = (kind: PresetKind): LayoutPage[] =>
  kind === "process" ? PROCESS_PAGES : kind === "filament" ? FILAMENT_PAGES : PRINTER_PAGES;

function placements(kind: PresetKind): Map<string, Placement> {
  const cached = cache.get(kind);
  if (cached) return cached;
  const index = new Map<string, Placement>();
  let order = 0;
  for (const page of pagesFor(kind)) {
    for (const group of page.groups) {
      for (const row of group.rows) {
        if (row.kind === "separator") continue;
        if (row.kind === "line") {
          for (const option of row.options) {
            if (!index.has(option.key))
              index.set(option.key, {
                page: page.title,
                group: group.title,
                order: order++,
                layoutLabel: option.label ?? row.label,
              });
          }
          continue;
        }
        if ((row.kind === "option" || row.kind === "widget") && !index.has(row.key))
          index.set(row.key, {
            page: page.title,
            group: group.title,
            order: order++,
            layoutLabel: row.label,
          });
      }
    }
  }
  cache.set(kind, index);
  return index;
}

export interface PresetRowPlacement {
  page: string;
  group: string;
  label: string;
  order: number;
  hasIndex: boolean;
  index: number | null;
}

const translateExtruder = (id: number, bbl: boolean) =>
  bbl && id === 1 ? "Left Extruder" : bbl && id === 2 ? "Right Extruder" : `Extruder ${id}`;

export function presetRowPlacement(
  kind: PresetKind,
  rowKey: string,
  def: ConfigOptionDef | undefined,
  row?: PresetChangeRow,
  bbl = false,
  multipleExtruders = false,
): PresetRowPlacement {
  const hash = rowKey.indexOf("#");
  const base = hash > 0 ? rowKey.slice(0, hash) : rowKey;
  const parsed = hash > 0 ? Number.parseInt(rowKey.slice(hash + 1), 10) : -1;
  const index = Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
  if (base === "extruders_count") {
    return { page: "General", group: "Capabilities", label: "Extruder count", order: -1, hasIndex: false, index: null };
  }
  const found = placements(kind).get(base);
  const label = def?.full_label || def?.label || found?.layoutLabel || base;
  let page = found?.page ?? def?.category ?? "Others";
  const onExtruderPage = page === "Extruder" || page.startsWith("Extruder ");
  if (row?.variant) {
    if (onExtruderPage) page = "Extruder";
    let variantLabel = row.variant.name;
    const namedExtruder = multipleExtruders && row.variant.extruder_id != null && row.variant.extruder_id > 0;
    if (namedExtruder && row.variant.extruder_id != null) {
      const extruderName = translateExtruder(row.variant.extruder_id, bbl);
      variantLabel = row.variant.several_on_extruder ? `${extruderName} (${variantLabel})` : extruderName;
    }
    if (onExtruderPage && namedExtruder) page = variantLabel;
    else if (row.variant.ambiguous) page = `${variantLabel}: ${page}`;
  } else if (index !== null && onExtruderPage) {
    page = translateExtruder(index + 1, bbl);
  }
  return {
    page,
    group: found?.group ?? "Others",
    label,
    order: found?.order ?? Number.MAX_SAFE_INTEGER,
    hasIndex: index !== null,
    index,
  };
}

export const PRESET_TYPE_TITLE: Record<PresetKind, string> = {
  process: "Process settings",
  filament: "Material settings",
  machine: "Printer settings",
};

export const PRESET_TYPE_ORDER: PresetKind[] = ["machine", "filament", "process"];
