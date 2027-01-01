export type Range = [number, number];

export interface SearchableAction {
  id: string;
  title: string;
  group: string;
  source?: string;
  full_label?: string;
  icon?: string;
  desc?: string;
  input?: "percent" | "tab";
  mode?: "simple" | "advanced" | "expert" | "develop";
}

export interface MatchEntry {
  useEyebrowGroup: boolean;
  title: Range[] | null;
  group: Range[] | null;
  source: Range[] | null;
}

export interface SearchResult<T extends SearchableAction> {
  list: T[];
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
