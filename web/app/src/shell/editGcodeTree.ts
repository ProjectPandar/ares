import type { ConfigOptionDef, CustomGcodePlaceholderNode } from "@ares-slicer/wasm";
import { slicer } from "../state/slicer";
import { PROCESS_PAGES } from "../sidebar/processLayout";
import { FILAMENT_PAGES, PRINTER_PAGES } from "../sidebar/presetLayout";
import type { LayoutPage, LayoutRow } from "../sidebar/layoutTypes";

const OTHER_PRESETS = ["filament_preset", "physical_printer_preset", "print_preset", "printer_preset"];

const rowKeys = (row: LayoutRow): string[] =>
  row.kind === "line" ? row.options.map(({ key }) => key) : row.kind === "separator" ? [] : [row.key];

function pageKeys(page: LayoutPage): Set<string> {
  const keys = new Set<string>();
  for (const section of page.groups) for (const row of section.rows) for (const key of rowKeys(row)) keys.add(key);
  return keys;
}

function group(icon: string, text: string, children: CustomGcodePlaceholderNode[]): CustomGcodePlaceholderNode {
  return {
    icon,
    text,
    key: null,
    typeText: null,
    labelLine: null,
    tooltip: null,
    expanded: false,
    children,
  };
}

function presetGroup(
  title: string,
  icon: string,
  pages: LayoutPage[],
  presetKeys: string[],
  nodes: ReadonlyMap<string, CustomGcodePlaceholderNode>,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  available: (key: string) => boolean,
): CustomGcodePlaceholderNode {
  const children: CustomGcodePlaceholderNode[] = [];
  const onPages = new Set<string>();
  for (const page of pages) {
    const keys = [...pageKeys(page)].filter(available).sort();
    for (const key of keys) onPages.add(key);
    children.push(
      group(
        "empty",
        page.title,
        keys.flatMap((key) => {
          const node = nodes.get(key);
          return node ? [node] : [];
        }),
      ),
    );
  }
  const extraKeys = presetKeys.filter((key) => defs.has(key) && !onPages.has(key) && nodes.has(key));
  children.push(...extraKeys.map((key) => nodes.get(key)!));
  return group(icon, title, children);
}

/** The tree of one G-code key: the core's built-in and specific groups plus the page-owned Presets subgroups. */
export async function loadEditGcodeTree(
  key: string,
  defs: ReadonlyMap<string, ConfigOptionDef>,
  configKeys: ReadonlySet<string>,
): Promise<CustomGcodePlaceholderNode[]> {
  const [base, processKeys, filamentKeys, machineKeys, fullDefaults] = await Promise.all([
    slicer.customGcodePlaceholders(key),
    slicer.customGcodePresetOptionKeys("process"),
    slicer.customGcodePresetOptionKeys("filament"),
    slicer.customGcodePresetOptionKeys("machine"),
    slicer.customGcodeFullConfigDefaultKeys(),
  ]);
  const defaults = new Set(fullDefaults);
  const available = (optionKey: string) =>
    defs.has(optionKey) && (defaults.has(optionKey) || configKeys.has(optionKey));
  const needed = new Set<string>(OTHER_PRESETS);
  for (const optionKey of [...processKeys, ...filamentKeys, ...machineKeys]) {
    if (available(optionKey)) needed.add(optionKey);
  }
  for (const page of [...PROCESS_PAGES, ...FILAMENT_PAGES, ...PRINTER_PAGES]) {
    for (const optionKey of pageKeys(page)) if (available(optionKey)) needed.add(optionKey);
  }
  const keys = [...needed].sort();
  const nodes = new Map(
    (await slicer.customGcodeOptionPlaceholders(keys))
      .filter((node): node is CustomGcodePlaceholderNode & { key: string } => node.key !== null)
      .map((node) => [node.key, node]),
  );
  const presets = group("cog", "Presets", [
    presetGroup("Print settings", "process", PROCESS_PAGES, processKeys, nodes, defs, available),
    presetGroup("Filament settings", "filament", FILAMENT_PAGES, filamentKeys, nodes, defs, available),
    presetGroup("Printer settings", "printer", PRINTER_PAGES, machineKeys, nodes, defs, available),
    ...OTHER_PRESETS.flatMap((optionKey) => {
      const node = nodes.get(optionKey);
      return node ? [node] : [];
    }),
  ]);
  return [...base, presets];
}

export function initialExpanded(tree: CustomGcodePlaceholderNode[], expanded: Record<string, boolean>, prefix = "") {
  tree.forEach((node, index) => {
    if (node.key !== null) return;
    const id = prefix ? `${prefix}.${index}` : `${index}`;
    expanded[id] = node.expanded;
    initialExpanded(node.children, expanded, id);
  });
  return expanded;
}

interface FilteredNode {
  node: CustomGcodePlaceholderNode;
  id: string;
  children: FilteredNode[];
}

function filterNodes(nodes: CustomGcodePlaceholderNode[], prefix: string, query: string): FilteredNode[] {
  const result: FilteredNode[] = [];
  nodes.forEach((node, index) => {
    const id = prefix ? `${prefix}.${index}` : `${index}`;
    if (node.key !== null) {
      if (!query || node.text.toLowerCase().includes(query)) result.push({ node, id, children: [] });
      return;
    }
    const children = filterNodes(node.children, id, query);
    if (!query || children.length > 0) result.push({ node, id, children });
  });
  return result;
}

export interface EditGcodeRow {
  node: CustomGcodePlaceholderNode;
  id: string;
  depth: number;
  parentId: string | null;
  hasChildren: boolean;
  expanded: boolean;
  highlight: { start: number; end: number } | null;
}

/** Visible rows of the filtered tree; search expands every branch and highlights only the first key hit. */
export function visibleEditGcodeRows(
  tree: CustomGcodePlaceholderNode[],
  expanded: Readonly<Record<string, boolean>>,
  search: string,
): EditGcodeRow[] {
  const query = search.toLowerCase();
  const filtered = filterNodes(tree, "", query);
  const rows: EditGcodeRow[] = [];
  let marked = false;
  const walk = (items: FilteredNode[], depth: number, parentId: string | null) => {
    for (const item of items) {
      const { node, id, children } = item;
      const hasChildren = children.length > 0;
      const open = query ? true : (expanded[id] ?? node.expanded);
      let highlight: EditGcodeRow["highlight"] = null;
      if (query && !marked && node.key !== null) {
        const start = node.text.toLowerCase().indexOf(query);
        if (start >= 0) {
          highlight = { start, end: start + query.length };
          marked = true;
        }
      }
      rows.push({ node, id, depth, parentId, hasChildren, expanded: open, highlight });
      if (hasChildren && open) walk(children, depth + 1, id);
    }
  };
  walk(filtered, 0, null);
  return rows;
}
