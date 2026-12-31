import type { ConfigOptionDef } from "@ares-slicer/wasm";
import { useEffect, useRef } from "react";
import { PRESET_TYPE_ORDER, PRESET_TYPE_TITLE, presetRowPlacement } from "../sidebar/presetChangeLayout";
import { presetValueText } from "../sidebar/presetValueText";
import type { UnsavedSection } from "../state/unsavedChanges";

export interface RowNode {
  kind: "row";
  id: string;
  key: string;
  label: string;
  oldText: string;
  newText: string;
  oldDisplay: string;
  newDisplay: string;
  oldColor: string | null;
  newColor: string | null;
  clipped: boolean;
}
export interface GroupNode {
  kind: "group";
  id: string;
  label: string;
  rows: RowNode[];
}
export interface PageNode {
  kind: "page";
  id: string;
  label: string;
  groups: GroupNode[];
}
export interface TypeNode {
  kind: "type";
  id: string;
  label: string;
  pages: PageNode[];
}

export const VALUE_CLIP_WIDTH = 140;
const measureContext = document.createElement("canvas").getContext("2d")!;
measureContext.font = '13px Inter, "Segoe UI", system-ui, sans-serif';
export const textWidth = (text: string) => measureContext.measureText(text).width;
export const clipsValue = (text: string) => text.includes("\n") || textWidth(text) > VALUE_CLIP_WIDTH;
export const shortValue = (text: string) => {
  if (!text || text.startsWith("#") || (!text.includes("\n") && text.length < 30)) return text;
  let max = 30;
  const newline = text.indexOf("\n");
  if (newline >= 0 && newline < max) max = newline;
  return `${text.slice(0, max)}...`;
};
export const tooltipText = (text: string) =>
  text.length <= 500 ? text : `${text.slice(0, 500)}...\n\nClick the compare button to see the full value.`;

export function sectionTree(
  section: UnsavedSection,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  bbl: boolean,
  multipleExtruders: boolean,
): TypeNode {
  const rows = section.rows.map((row) => {
    const base = row.key.split("#")[0];
    const placement = presetRowPlacement(section.kind, row.key, defs.get(base), row, bbl, multipleExtruders);
    const oldText = presetValueText(row.key, row.old, defs);
    const newText = presetValueText(row.key, row.new, defs);
    const oldColor = oldText.startsWith("#") ? oldText : null;
    const newColor = newText.startsWith("#") ? newText : null;
    let oldDisplay = oldText;
    let newDisplay = newText;
    if (oldColor) oldDisplay = "";
    else if (newColor) oldDisplay = "Undefined";
    if (newColor) newDisplay = "";
    else if (oldColor) newDisplay = "Undefined";
    return {
      placement,
      node: {
        kind: "row" as const,
        id: `${section.id}:${row.key}`,
        key: row.key,
        label: placement.label,
        oldText,
        newText,
        oldDisplay,
        newDisplay,
        oldColor,
        newColor,
        clipped: clipsValue(oldText) || clipsValue(newText),
      },
    };
  });
  rows.sort(
    (left, right) => left.placement.order - right.placement.order || left.node.key.localeCompare(right.node.key),
  );
  const pages = new Map<string, Map<string, RowNode[]>>();
  for (const { placement, node } of rows) {
    const page = pages.get(placement.page) ?? new Map<string, RowNode[]>();
    pages.set(placement.page, page);
    const group = page.get(placement.group) ?? [];
    page.set(placement.group, group);
    group.push(node);
  }
  return {
    kind: "type",
    id: `type:${section.id}`,
    label: PRESET_TYPE_TITLE[section.kind],
    pages: [...pages.entries()].map(([pageLabel, groups]) => ({
      kind: "page",
      id: `page:${section.id}:${pageLabel}`,
      label: pageLabel,
      groups: [...groups.entries()].map(([groupLabel, groupRows]) => ({
        kind: "group",
        id: `group:${section.id}:${pageLabel}:${groupLabel}`,
        label: groupLabel,
        rows: groupRows,
      })),
    })),
  };
}

export function buildTrees(
  sections: readonly UnsavedSection[],
  defs: ReadonlyMap<string, ConfigOptionDef>,
  bbl: boolean,
  multipleExtruders: boolean,
): TypeNode[] {
  const trees: TypeNode[] = [];
  const types = new Set(sections.map((section) => section.kind));
  for (const kind of PRESET_TYPE_ORDER.filter((entry) => types.has(entry))) {
    const matching = sections.filter((section) => section.kind === kind);
    for (const section of matching) trees.push(sectionTree(section, defs, bbl, multipleExtruders));
  }
  return trees;
}

export function SelectBox({
  label,
  checked,
  indeterminate,
  onChange,
}: {
  label: string;
  checked: boolean;
  indeterminate: boolean;
  onChange: (checked: boolean) => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (ref.current) ref.current.indeterminate = indeterminate;
  }, [indeterminate]);
  return (
    <input
      ref={ref}
      type="checkbox"
      aria-label={label}
      checked={checked}
      onChange={(event) => onChange(event.target.checked)}
    />
  );
}
