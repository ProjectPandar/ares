export interface SpeedDialStats {
  count: number;
  last: number;
}

export interface SpeedDialConfig {
  enabled: boolean;
  recentCount: number;
  favourites: string[];
  stats: Record<string, SpeedDialStats>;
  tooltipExpanded: boolean;
}

export const SPEED_DIAL_RECENT_MIN = 0;
export const SPEED_DIAL_RECENT_MAX = 10;
export const SPEED_DIAL_RECENT_DEFAULT = 5;

export const DEFAULT_SPEED_DIAL: SpeedDialConfig = {
  enabled: true,
  recentCount: SPEED_DIAL_RECENT_DEFAULT,
  favourites: [],
  stats: {},
  tooltipExpanded: true,
};

const isRecord = (value: unknown): value is Record<string, unknown> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

function validStats(value: unknown): value is Record<string, SpeedDialStats> {
  return (
    isRecord(value) &&
    Object.values(value).every(
      (entry) =>
        isRecord(entry) &&
        Number.isInteger(entry.count) &&
        (entry.count as number) >= 0 &&
        typeof entry.last === "number" &&
        Number.isFinite(entry.last),
    )
  );
}

export function isSpeedDialConfig(value: unknown): value is SpeedDialConfig {
  return (
    isRecord(value) &&
    typeof value.enabled === "boolean" &&
    Number.isInteger(value.recentCount) &&
    (value.recentCount as number) >= SPEED_DIAL_RECENT_MIN &&
    (value.recentCount as number) <= SPEED_DIAL_RECENT_MAX &&
    Array.isArray(value.favourites) &&
    value.favourites.every((id) => typeof id === "string") &&
    validStats(value.stats) &&
    typeof value.tooltipExpanded === "boolean"
  );
}

function capFavourites(ids: readonly string[]): string[] {
  const out: string[] = [];
  for (const id of ids) {
    if (out.length >= 10) break;
    if (!out.includes(id)) out.push(id);
  }
  return out;
}

export function cleanSpeedDialConfig(value: unknown): SpeedDialConfig {
  if (!isRecord(value)) return { ...DEFAULT_SPEED_DIAL, favourites: [], stats: {} };
  const stats: Record<string, SpeedDialStats> = {};
  if (isRecord(value.stats)) {
    for (const [id, entry] of Object.entries(value.stats)) {
      if (
        isRecord(entry) &&
        Number.isInteger(entry.count) &&
        (entry.count as number) >= 0 &&
        typeof entry.last === "number" &&
        Number.isFinite(entry.last)
      )
        stats[id] = { count: entry.count as number, last: entry.last };
    }
  }
  return {
    enabled: typeof value.enabled === "boolean" ? value.enabled : true,
    recentCount:
      Number.isInteger(value.recentCount) &&
      (value.recentCount as number) >= SPEED_DIAL_RECENT_MIN &&
      (value.recentCount as number) <= SPEED_DIAL_RECENT_MAX
        ? (value.recentCount as number)
        : SPEED_DIAL_RECENT_DEFAULT,
    favourites: Array.isArray(value.favourites)
      ? capFavourites(value.favourites.filter((id): id is string => typeof id === "string"))
      : [],
    stats,
    tooltipExpanded: typeof value.tooltipExpanded === "boolean" ? value.tooltipExpanded : true,
  };
}

/** `ActionRegistry.cpp:87-94`: frequency halved every 30 idle days. */
export function frecencyScore(count: number, last: number, nowSeconds: number): number {
  if (count <= 0) return 0;
  const age = Math.max(0, (nowSeconds - last) / 86400);
  return count * Math.pow(2, -age / 30);
}

export function sortByFrecency<T extends { id: string; title: string; source?: string }>(
  actions: readonly T[],
  stats: Record<string, SpeedDialStats>,
  nowSeconds: number,
): T[] {
  const score = (action: T) => {
    const entry = stats[action.id];
    return entry ? frecencyScore(entry.count, entry.last, nowSeconds) : 0;
  };
  return [...actions].sort((a, b) => {
    const sa = score(a);
    const sb = score(b);
    if (sa !== sb) return sb - sa;
    if (a.title !== b.title) return a.title < b.title ? -1 : 1;
    const sourceA = a.source || "";
    const sourceB = b.source || "";
    if (sourceA !== sourceB) return sourceA < sourceB ? -1 : 1;
    return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
  });
}

export function recentActions<T extends { id: string }>(
  actions: readonly T[],
  stats: Record<string, SpeedDialStats>,
  limit: number,
): T[] {
  if (limit <= 0) return [];
  return actions
    .filter((action) => (stats[action.id]?.last ?? 0) > 0)
    .sort((a, b) => {
      const lastA = stats[a.id]!.last;
      const lastB = stats[b.id]!.last;
      if (lastA !== lastB) return lastB - lastA;
      return a.id < b.id ? -1 : a.id > b.id ? 1 : 0;
    })
    .slice(0, limit);
}
