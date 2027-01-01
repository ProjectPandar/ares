import { K_FAV_LIMIT, MODE_RANK, PHASE_CLICK_GRACE_MS, ROW_H, SECTION_H, T, type SearchableAction } from "./types";
import { fuzzyRanges } from "./fuzzy";
import { searchActions } from "./search";

export * from "./types";
export * from "./fuzzy";
export * from "./search";

export function actionCategory(action: SearchableAction | null | undefined): string {
  if (!action) return T("sd_other", "Other");
  if (action.group) return action.group;
  const source = action.source || "";
  const separator = source.indexOf(" : ");
  const category = separator === -1 ? source : source.slice(0, separator);
  return category || T("sd_other", "Other");
}

export function actionEyebrow(action: SearchableAction | null | undefined): string {
  return (action && (action.group || action.source)) || "";
}

export function groupActions(list: readonly SearchableAction[]): SearchableAction[] {
  const buckets: Record<string, SearchableAction[]> = Object.create(null);
  const order: string[] = [];
  for (const action of list || []) {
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
  let out: SearchableAction[] = [];
  for (const category of order) out = out.concat(buckets[category]!);
  return out;
}

export function shouldRenderActionList(query: string): boolean {
  return !!String(query || "").trim();
}

export function commandList(
  actions: readonly SearchableAction[],
  recents: readonly SearchableAction[],
  query: string,
): SearchableAction[] {
  const all = [...(actions || [])];
  if (shouldRenderActionList(query)) return searchActions(all, query).list;
  const recent = [...(recents || [])];
  const recentIds = new Set(recent.map((action) => action.id));
  const rest = all.filter((action) => !recentIds.has(action.id));
  return recent.concat(groupActions(rest));
}

export function commandSections(
  list: readonly SearchableAction[],
  recentsLen: number,
  query: string,
): Record<number, string> | null {
  if (shouldRenderActionList(query) || !list || !list.length) return null;
  const sections: Record<number, string> = {};
  if (recentsLen > 0) sections[0] = T("sd_recent", "Recent");
  let previous: string | null = null;
  for (let i = recentsLen; i < list.length; i++) {
    const category = actionCategory(list[i]);
    if (i === recentsLen || category !== previous) sections[i] = category;
    previous = category;
  }
  return sections;
}

export function selectedActionId(
  selection: { zone: string; i: number },
  actions: readonly SearchableAction[],
  favIds: readonly string[],
): string | null {
  if (selection.zone === "fav") return favIds[selection.i] ?? null;
  if (!actions || !actions.length) return null;
  return actions[selection.i]?.id ?? null;
}

export function detailActionId(
  hoverId: string | null,
  selection: { zone: string; i: number },
  actions: readonly SearchableAction[],
  favIds: readonly string[],
): string | null {
  return hoverId || selectedActionId(selection, actions, favIds);
}

export function actionHasWiki(action: SearchableAction | null | undefined): boolean {
  return !!(action && action.wiki);
}

export function actionHasDetail(action: SearchableAction | null | undefined): boolean {
  return !!(action && ((action.desc && action.desc.length) || action.wiki));
}

export function detailToggleVisible(action: SearchableAction | null | undefined): boolean {
  return !!(action && action.desc && action.desc.length);
}

export function actionIcon(action: SearchableAction | null | undefined): string {
  return action && action.icon ? action.icon : "";
}

export function tileIcon(action: SearchableAction | null | undefined): string {
  return actionIcon(action) || "action_default";
}

export function foldLabel(value: string | undefined): string {
  return String(value || "")
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "");
}

export function prettySource(source: string | undefined): string {
  return String(source || "")
    .toLowerCase()
    .replace(/\b\w/g, (char) => char.toUpperCase());
}

export function actionLabel(action: SearchableAction, actions?: readonly SearchableAction[]): string {
  let label = T("sd_action_from", "%s from %s", action.title, prettySource(action.source || action.group || ""));
  if (actions && actions.length) {
    const mine = foldLabel(action.title) + "|" + foldLabel(action.source || action.group || "");
    const clash =
      actions.filter((other) => foldLabel(other.title) + "|" + foldLabel(other.source || other.group || "") === mine)
        .length > 1;
    if (clash) label += ` (${action.id})`;
  }
  return label;
}

export function needsModeSwitch(item: { mode?: string } | null | undefined, userMode: string | undefined): boolean {
  const need = MODE_RANK[(item && item.mode) || "simple"] || 0;
  const have = MODE_RANK[userMode || "simple"] || 0;
  return need > have;
}

export function modeBadge(item: { mode?: string } | null | undefined, userMode: string | undefined): string {
  if (!needsModeSwitch(item, userMode)) return "";
  if (item?.mode === "develop") return T("sd_mode_develop", "Developer");
  if (item?.mode === "expert") return T("sd_mode_expert", "Expert");
  if (item?.mode === "advanced") return T("sd_mode_advanced", "Advanced");
  return "";
}

export function resultCountText(total: number, shown: number, query: string): string {
  return String(query || "").trim()
    ? T("sd_result_count", "Matching actions: %s", String(shown))
    : T("sd_result_count_all", "Actions: %s", String(total));
}

export function tabTitle(tab: { title?: string; id: string }): string {
  const title = tab && tab.title ? String(tab.title).trim() : "";
  return title || prettySource((tab && tab.id) || "");
}

export function filterTabs<T extends { id: string; title?: string }>(tabs: readonly T[], query: string): T[] {
  const q = (query || "").trim();
  if (!q) return [...(tabs || [])];
  return (tabs || []).filter((tab) => !!(fuzzyRanges(tabTitle(tab), q, false) || fuzzyRanges(tab.id, q, false)));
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

export function phaseClickIgnored(now: number, enteredAt: number): boolean {
  return enteredAt > 0 && now - enteredAt < PHASE_CLICK_GRACE_MS;
}

export function visibleFavourites(favourites: readonly string[], actions: readonly SearchableAction[]): string[] {
  const seen = new Set((actions || []).map((action) => action.id));
  return (favourites || []).filter((id, index, all) => seen.has(id) && all.indexOf(id) === index);
}

export function favSlotForIndex(index: number): string | null {
  if (index < 0 || index >= K_FAV_LIMIT) return null;
  return index < 9 ? String(index + 1) : "0";
}

export function favIndexForDigit(digit: string): number {
  const code = String(digit || "").charCodeAt(0);
  if (code >= 49 && code <= 57) return code - 49;
  if (code === 48) return 9;
  return -1;
}

export function favDigitFromEvent(event: { code?: string; key?: string } | null | undefined): string {
  const match = /^(?:Digit|Numpad)([0-9])$/.exec((event && event.code) || "");
  return match ? match[1]! : (event && event.key) || "";
}

export function revealTarget(total: number, fromIndex: number, size: number): number {
  return Math.min(total, Math.max(0, fromIndex) + size);
}

export function spacerHeight(total: number, rendered: number, totalSections: number, renderedSections: number): number {
  return Math.max(0, total - rendered) * ROW_H + Math.max(0, totalSections - renderedSections) * SECTION_H;
}

export function stateFromPayload(payload: {
  actions?: SearchableAction[];
  favourites?: string[];
  recent?: SearchableAction[];
  user_mode?: string;
  tooltip_expanded?: boolean;
}) {
  return {
    actions: payload.actions || [],
    favourites: payload.favourites || [],
    recent: payload.recent || [],
    userMode: payload.user_mode || "simple",
    tooltipExpanded: payload.tooltip_expanded !== false,
  };
}
