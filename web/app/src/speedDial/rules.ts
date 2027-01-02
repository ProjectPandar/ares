import { K_FAV_LIMIT, ROW_H, SECTION_H, type SearchableAction } from "./types";
import { fuzzyRanges } from "./fuzzy";
import { searchActions } from "./search";

export * from "./types";
export * from "./fuzzy";
export * from "./search";

export function actionCategory(action: SearchableAction): string {
  if (action.group) return action.group;
  const source = action.source || "";
  const separator = source.indexOf(" : ");
  const category = separator === -1 ? source : source.slice(0, separator);
  return category || "Other";
}

export function actionEyebrow(action: SearchableAction): string {
  return action.group || action.source || "";
}

export function groupActions<T extends SearchableAction>(list: readonly T[]): T[] {
  const buckets: Record<string, T[]> = Object.create(null);
  const order: string[] = [];
  for (const action of list) {
    const category = actionCategory(action);
    if (!buckets[category]) {
      buckets[category] = [];
      order.push(category);
    }
    buckets[category]!.push(action);
  }
  order.sort((x, y) => {
    const a = x.toLowerCase();
    const b = y.toLowerCase();
    return a < b ? -1 : a > b ? 1 : 0;
  });
  let out: T[] = [];
  for (const category of order) out = out.concat(buckets[category]!);
  return out;
}

export function shouldRenderActionList(query: string): boolean {
  return !!query.trim();
}

export function commandList<T extends SearchableAction>(
  actions: readonly T[],
  recents: readonly T[],
  query: string,
): T[] {
  const all = [...actions];
  if (shouldRenderActionList(query)) return searchActions(all, query).list;
  const recent = [...recents];
  const recentIds = new Set(recent.map((action) => action.id));
  const rest = all.filter((action) => !recentIds.has(action.id));
  return recent.concat(groupActions(rest));
}

export function commandSections(
  list: readonly SearchableAction[],
  recentsLen: number,
  query: string,
): Record<number, string> | null {
  if (shouldRenderActionList(query) || !list.length) return null;
  const sections: Record<number, string> = {};
  if (recentsLen > 0) sections[0] = "Recent";
  let previous: string | null = null;
  for (let i = recentsLen; i < list.length; i++) {
    const category = actionCategory(list[i]!);
    if (i === recentsLen || category !== previous) sections[i] = category;
    previous = category;
  }
  return sections;
}

export function tileIcon(action: SearchableAction): string {
  return action.icon || "action_default";
}

function foldLabel(value: string): string {
  return value.toLowerCase().replace(/[^a-z0-9]+/g, "");
}

export function prettySource(source: string): string {
  return source.toLowerCase().replace(/\b\w/g, (char) => char.toUpperCase());
}

interface LabelParts {
  sig: Record<string, string>;
  count: Record<string, number>;
}

const labelCaches = new WeakMap<readonly SearchableAction[], LabelParts>();

function labelParts(actions: readonly SearchableAction[]): LabelParts {
  const cached = labelCaches.get(actions);
  if (cached) return cached;
  const sig: Record<string, string> = {};
  const count: Record<string, number> = {};
  for (const action of actions) {
    const key = foldLabel(action.title) + "|" + foldLabel(action.source || action.group || "");
    sig[action.id] = key;
    count[key] = (count[key] ?? 0) + 1;
  }
  const parts = { sig, count };
  labelCaches.set(actions, parts);
  return parts;
}

export function actionLabel(action: SearchableAction, actions: readonly SearchableAction[]): string {
  let label = `${action.title} from ${prettySource(action.source || action.group || "")}`;
  if (actions.length) {
    const cache = labelParts(actions);
    const mine = cache.sig[action.id];
    const clash =
      mine !== undefined
        ? (cache.count[mine] ?? 0) > 1
        : actions.filter(
            (other) =>
              foldLabel(other.title) + "|" + foldLabel(other.source || other.group || "") ===
              foldLabel(action.title) + "|" + foldLabel(action.source || action.group || ""),
          ).length > 1;
    if (clash) label += ` (${action.id})`;
  }
  return label;
}

export function resultCountText(total: number, shown: number, query: string): string {
  return query.trim() ? `Matching actions: ${shown}` : `Actions: ${total}`;
}

export function nextSel(
  selection: { zone: string; i: number },
  key: string,
  listLen: number,
  favLen: number,
): { zone: string; i: number } {
  const zone = selection.zone;
  const i = selection.i;
  const last = Math.max(0, listLen - 1);
  if (key === "ArrowDown") {
    if (zone === "fav") return { zone: "list", i: 0 };
    return { zone: "list", i: i >= last ? 0 : i + 1 };
  }
  if (key === "ArrowUp") {
    if (zone === "list") {
      if (i <= 0) return favLen ? { zone: "fav", i: 0 } : { zone: "list", i: last };
      return { zone: "list", i: i - 1 };
    }
    return { zone, i };
  }
  if (key === "ArrowLeft" && zone === "fav") return { zone: "fav", i: Math.max(0, i - 1) };
  if (key === "ArrowRight" && zone === "fav") return { zone: "fav", i: Math.min(favLen - 1, i + 1) };
  return { zone, i };
}

export function visibleFavourites(favourites: readonly string[], actions: readonly SearchableAction[]): string[] {
  const seen = new Set(actions.map((action) => action.id));
  return favourites.filter((id, index, all) => seen.has(id) && all.indexOf(id) === index);
}

export function favSlotForIndex(index: number): string | null {
  if (index < 0 || index >= K_FAV_LIMIT) return null;
  return index < 9 ? String(index + 1) : "0";
}

export function favIndexForDigit(digit: string): number {
  const code = digit.charCodeAt(0);
  if (code >= 49 && code <= 57) return code - 49;
  if (code === 48) return 9;
  return -1;
}

export function favDigitFromEvent(event: Pick<KeyboardEvent, "code" | "key">): string {
  const match = /^(?:Digit|Numpad)([0-9])$/.exec(event.code);
  return match ? match[1]! : event.key;
}

export function revealTarget(total: number, fromIndex: number, size: number): number {
  return Math.min(total, Math.max(0, fromIndex) + size);
}

export function spacerHeight(total: number, rendered: number, totalSections: number, renderedSections: number): number {
  return Math.max(0, total - rendered) * ROW_H + Math.max(0, totalSections - renderedSections) * SECTION_H;
}

export interface TabOption {
  id: string;
  title?: string;
  icon?: string;
}

export function tabTitle(tab: TabOption): string {
  const title = tab.title ? tab.title.trim() : "";
  return title || prettySource(tab.id);
}

export function filterTabs<T extends TabOption>(tabs: readonly T[], query: string): T[] {
  const q = query.trim();
  if (!q) return [...tabs];
  return tabs.filter((tab) => !!(fuzzyRanges(tabTitle(tab), q, false) || fuzzyRanges(tab.id, q, false)));
}

const PHASE_CLICK_GRACE_MS = 500;

export function phaseClickIgnored(now: number, enteredAt: number): boolean {
  return enteredAt > 0 && now - enteredAt < PHASE_CLICK_GRACE_MS;
}

export function clampIndex(index: number, length: number): number {
  return Math.max(0, Math.min(index, Math.max(0, length - 1)));
}

export function phasePlaceholder(phase: string): string {
  return phase === "percent" ? "Go to layer % (0-100)" : phase === "tab" ? "Go to tab" : "Search actions";
}

export function phaseCount(
  phase: string,
  query: string,
  tabCount: number,
  poolCount: number,
  shown: number,
): string | null {
  if (phase === "tab") {
    if (!tabCount) return null;
    return query.trim() ? `Matching tabs: ${tabCount}` : `Tabs: ${tabCount}`;
  }
  if (phase === "commands" && query.trim() && shown) return resultCountText(poolCount, shown, query);
  return null;
}

export const MODE_RANK: Record<string, number> = { simple: 0, advanced: 1, expert: 2, develop: 3 };

export function needsModeSwitch(item: { mode?: string } | undefined, userMode: string): boolean {
  const need = MODE_RANK[item?.mode || "simple"] || 0;
  const have = MODE_RANK[userMode || "simple"] || 0;
  return need > have;
}

export function modeLabel(mode: string): string {
  if (mode === "advanced") return "Advanced";
  if (mode === "expert") return "Expert";
  if (mode === "develop") return "Developer";
  return "Simple";
}

export function modeBadge(item: { mode?: string } | undefined, userMode: string): string {
  if (!needsModeSwitch(item, userMode)) return "";
  if (item?.mode === "develop") return "Developer";
  if (item?.mode === "expert") return "Expert";
  if (item?.mode === "advanced") return "Advanced";
  return "";
}
