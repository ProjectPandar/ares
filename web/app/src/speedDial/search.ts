import {
  SCORE_CONTIGUOUS,
  SCORE_GROUP,
  SCORE_PHRASE,
  SCORE_TITLE,
  type MatchEntry,
  type Range,
  type SearchableAction,
  type SearchResult,
} from "./types";
import { escapeRegExp, fuzzyRangesNorm, normText } from "./fuzzy";

interface SearchField {
  text: (action: SearchableAction) => string | undefined;
  weight: number;
  range: keyof MatchEntry | null;
}

export const SEARCH_FIELDS: SearchField[] = [
  { text: (a) => a.title, weight: SCORE_TITLE, range: "title" },
  { text: (a) => a.group, weight: SCORE_GROUP, range: "group" },
  { text: (a) => a.source, weight: 0, range: "source" },
  { text: (a) => a.full_label, weight: 0, range: null },
];

interface PreparedField {
  norm: string;
  weight: number;
  range: keyof MatchEntry | null;
}

const fieldCache = new WeakMap<SearchableAction, PreparedField[]>();

export function searchFields(action: SearchableAction): PreparedField[] {
  let fields = fieldCache.get(action);
  if (!fields) {
    fields = [];
    for (const field of SEARCH_FIELDS) {
      const norm = normText(field.text(action) || "", false);
      if (norm) fields.push({ norm, weight: field.weight, range: field.range });
    }
    fieldCache.set(action, fields);
  }
  return fields;
}

interface FieldMatch {
  score: number;
  ranges: Range[];
  contiguous: boolean;
}

export function fieldMatchScore(norm: string, needle: string, wwRe: RegExp): FieldMatch | null {
  if (!needle) return null;
  const m = wwRe.exec(norm || "");
  if (m) return { score: 1000 - m.index * 10, ranges: [[m.index, m.index + m[0].length]], contiguous: true };
  const ranges = fuzzyRangesNorm(norm || "", needle);
  if (!ranges) return null;
  let gaps = 0;
  let len = 0;
  for (let i = 0; i < ranges.length; i++) {
    if (i > 0) gaps += ranges[i]![0] - ranges[i - 1]![1];
    len += ranges[i]![1] - ranges[i]![0];
  }
  return {
    score: 1000 - ranges[0]![0] * 10 - gaps * 10,
    ranges,
    contiguous: ranges.length === 1 && len === needle.length,
  };
}

export function queryTokens(query: string): string[] {
  const norm = normText(String(query || "").trim(), false);
  return norm ? norm.split(/\s+/).filter(Boolean) : [];
}

export function tokenWordRe(token: string): RegExp {
  return new RegExp(`\\b${escapeRegExp(token)}\\b`);
}

interface FieldMatches {
  score: number;
  ranges: Partial<Record<keyof MatchEntry, Range[]>>;
}

export function matchFields(action: SearchableAction, needle: string, wwRe: RegExp): FieldMatches | null {
  const fields = searchFields(action);
  let best: number | null = null;
  let ranges: Partial<Record<keyof MatchEntry, Range[]>> | null = null;
  for (const field of fields) {
    const m = fieldMatchScore(field.norm, needle, wwRe);
    if (!m) continue;
    const value = (m.contiguous ? SCORE_CONTIGUOUS : 0) + field.weight + m.score;
    if (best === null || value > best) best = value;
    if (field.range) (ranges ||= {})[field.range] = m.ranges;
  }
  return best === null ? null : { score: best, ranges: ranges || {} };
}

export function mergeRanges(ranges: (Range[] | undefined)[]): Range[] | null {
  const flat: Range[] = [];
  for (const list of ranges) if (list) for (const range of list) flat.push([range[0], range[1]]);
  if (!flat.length) return null;
  flat.sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const out: Range[] = [flat[0]!.slice() as Range];
  for (let i = 1; i < flat.length; i++) {
    const last = out[out.length - 1]!;
    if (flat[i]![0] <= last[1]) last[1] = Math.max(last[1], flat[i]![1]);
    else out.push(flat[i]!.slice() as Range);
  }
  return out;
}

export function modeFilterFromQuery(query: string): string[] {
  const MODE_WORDS: Record<string, string> = {
    advanced: "advanced",
    expert: "expert",
    developer: "develop",
    develop: "develop",
  };
  const found: string[] = [];
  normText(String(query || "").trim(), false)
    .split(/[^a-z0-9]+/)
    .forEach((word) => {
      const mode = MODE_WORDS[word];
      if (mode && !found.includes(mode)) found.push(mode);
    });
  return found;
}

export function searchActions(actions: readonly SearchableAction[], query: string): SearchResult {
  const q = (query || "").trim();
  const list = [...actions];
  if (!q) return { list, matchIndex: {} };
  const needle = normText(q, false);
  const tokens = queryTokens(q);
  const tokenRes = tokens.map(tokenWordRe);
  const modes = modeFilterFromQuery(q);
  const wwRe = new RegExp(`\\b${escapeRegExp(needle)}\\b`);
  const tokenPass = tokens.length !== 1 || tokens[0] !== needle;
  const matchIndex: Record<string, MatchEntry> = {};
  const scored: { a: SearchableAction; s: number; ranges: Partial<Record<keyof MatchEntry, Range[]>> }[] = [];
  const seen = new Set<string>();
  for (const action of list) {
    const phrase = matchFields(action, needle, wwRe);
    let score: number;
    let ranges: Partial<Record<keyof MatchEntry, Range[]>>;
    if (phrase) {
      score = phrase.score + SCORE_PHRASE;
      ranges = phrase.ranges;
    } else {
      if (!tokenPass) continue;
      let sum = 0;
      let all = true;
      const perField: Record<string, Range[][]> = {};
      for (let i = 0; i < tokens.length; i++) {
        const m = matchFields(action, tokens[i]!, tokenRes[i]!);
        if (!m) {
          all = false;
          break;
        }
        sum += m.score;
        for (const key of Object.keys(m.ranges) as (keyof MatchEntry)[]) {
          (perField[key] ||= []).push(m.ranges[key]!);
        }
      }
      if (!all) continue;
      score = sum;
      ranges = {};
      for (const key of Object.keys(perField) as (keyof MatchEntry)[])
        ranges[key] = mergeRanges(perField[key]!) ?? undefined;
    }
    matchIndex[action.id] = {
      useEyebrowGroup: !!action.group,
      title: ranges.title ?? null,
      group: ranges.group ?? null,
      source: ranges.source ?? null,
    };
    scored.push({ a: action, s: score, ranges });
    seen.add(action.id);
  }
  scored.sort((x, y) => {
    if (x.s !== y.s) return y.s - x.s;
    if (x.a.title !== y.a.title) return x.a.title < y.a.title ? -1 : 1;
    return x.a.id < y.a.id ? -1 : x.a.id > y.a.id ? 1 : 0;
  });
  let result = scored.map((entry) => entry.a);
  if (modes.length) {
    const extras = list.filter((action) => !seen.has(action.id) && modes.includes(action.mode ?? ""));
    extras.sort((x, y) => {
      if (x.title !== y.title) return x.title < y.title ? -1 : 1;
      return x.id < y.id ? -1 : x.id > y.id ? 1 : 0;
    });
    result = result.concat(extras);
  }
  return { list: result, matchIndex };
}

export function completionWords(text: string | undefined): string[] {
  return String(text || "")
    .split(/[\s:]+/)
    .filter(Boolean);
}

export function completionFor(query: string, list: readonly SearchableAction[]) {
  const raw = String(query || "");
  const parts = raw.match(/(\S+)\s*$/);
  if (!parts) return null;
  const prefix = normText(parts[1], false);
  if (!prefix) return null;
  for (const action of (list || []).slice(0, 10)) {
    const fields = [action.title, action.group, action.source, action.full_label];
    for (const field of fields) {
      for (const word of completionWords(field)) {
        const norm = normText(word, false);
        if (norm.length > prefix.length && norm.indexOf(prefix) === 0)
          return { suffix: word.slice(prefix.length), word, id: action.id };
      }
    }
  }
  return null;
}
