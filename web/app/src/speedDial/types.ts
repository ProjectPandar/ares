export type Range = [number, number];

export interface SearchableAction {
  id: string;
  title: string;
  group: string;
  source?: string;
  full_label?: string;
  kind?: string;
  mode?: string;
  input?: string;
  icon?: string;
  desc?: string;
  wiki?: boolean;
}

export interface MatchEntry {
  useEyebrowGroup: boolean;
  title: Range[] | null;
  group: Range[] | null;
  source: Range[] | null;
}

export interface SearchResult {
  list: SearchableAction[];
  matchIndex: Record<string, MatchEntry>;
}

export const SCORE_CONTIGUOUS = 100000;
export const SCORE_TITLE = 2000;
export const SCORE_GROUP = 1000;
export const SCORE_PHRASE = 10000000;
export const K_FAV_LIMIT = 10;
export const K_ROWS = 50;
export const ROW_H = 44;
export const SECTION_H = 30;
export const PHASE_CLICK_GRACE_MS = 500;
export const MODE_RANK: Record<string, number> = { simple: 0, advanced: 1, expert: 2, develop: 3 };

export const UI_STRINGS: Record<string, string> = {};

export function T(key: string, fallback: string, ...args: string[]): string {
  const template = UI_STRINGS[key] !== undefined ? UI_STRINGS[key] : fallback;
  let value = template;
  for (let i = 0; i < args.length; i++) value = value.replace("%s", args[i]!);
  return value.split("%%").join("%");
}
