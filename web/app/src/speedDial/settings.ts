import type { SettingsSearchMatch } from "@ares-slicer/wasm";
import { jumpToSetting } from "../state/warningLinks";
import type { SpeedDialAction } from "./actions";

interface CatalogEntry {
  key: string;
  kind: "process" | "filament" | "printer";
  label: string;
  group: string;
  category: string;
  mode?: "simple" | "advanced" | "expert" | "develop";
  icon?: string;
  row_label?: string;
}

const TYPE_ID: Record<SettingsSearchMatch["kind"], number> = { process: 1, filament: 3, printer: 5 };
const TYPE_CONTEXT: Record<SettingsSearchMatch["kind"], string> = {
  process: "Process",
  filament: "Filament",
  printer: "Printer",
};

/** Settings actions from the settings-search catalog JSON and its all-modes matches. */
export function settingsActionsFromCatalog(
  catalogJson: string,
  matches: readonly SettingsSearchMatch[],
): SpeedDialAction[] {
  const entries = (JSON.parse(catalogJson) as { entries: CatalogEntry[] }).entries;
  const byKey = new Map<string, CatalogEntry[]>();
  for (const entry of entries) {
    const key = `${entry.kind}:${entry.key}`;
    const list = byKey.get(key);
    if (list) list.push(entry);
    else byKey.set(key, [entry]);
  }
  const actions: SpeedDialAction[] = [];
  for (const match of matches) {
    const candidates = byKey.get(`${match.kind}:${match.key}`);
    const entry = candidates?.find((candidate) => candidate.group === match.group) ?? candidates?.[0];
    if (!entry) continue;
    const mode = entry.mode || "simple";
    if (mode === "develop") continue;
    const title = entry.row_label || entry.label;
    const keyForId = match.extruderIndex !== null ? `${match.key}#${match.extruderIndex}` : match.key;
    actions.push({
      id: `orca_setting:${keyForId}:${TYPE_ID[match.kind]}`,
      title,
      group: "",
      icon: entry.icon ?? "",
      source: [TYPE_CONTEXT[match.kind], match.category, match.group].filter(Boolean).join(" : "),
      full_label: entry.label !== title ? entry.label : undefined,
      desc: match.tooltip || undefined,
      mode,
      run: () => jumpToSetting(match.key, match.kind, match.page),
    });
  }
  return actions;
}
