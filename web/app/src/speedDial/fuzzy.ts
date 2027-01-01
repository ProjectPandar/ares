import type { Range } from "./types";

export function foldChar(ch: string): string {
  if (ch.length === 1 && ch.charCodeAt(0) < 0x80) return ch;
  if (ch >= "\u2010" && ch <= "\u2015") return "-";
  return ch.normalize("NFD").replace(/\p{Diacritic}/gu, "");
}

export function normStable(ch: string, caseSensitive: boolean): string {
  const folded = foldChar(ch);
  const stable = folded.length === 1 ? folded : ch;
  if (caseSensitive) return stable;
  const lower = stable.toLowerCase();
  return lower.length === 1 ? lower : stable;
}

export function normText(text: string | undefined, caseSensitive = false): string {
  const src = text || "";
  let out = "";
  for (let i = 0; i < src.length; i++) out += normStable(src[i]!, caseSensitive);
  return out;
}

export function normChar(ch: string, caseSensitive: boolean): string {
  const folded = foldChar(ch);
  return caseSensitive ? folded : folded.toLowerCase();
}

export function escapeRegExp(value: string): string {
  return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
}

export function fuzzyRangesNorm(haystackNorm: string, needleNorm: string): Range[] | null {
  const t = haystackNorm || "";
  const needle = needleNorm || "";
  if (!needle) return null;
  let best: { ranges: Range[]; span: number; start: number } | null = null;
  for (let start = 0; start < t.length; start++) {
    if (t[start] !== needle[0]) continue;
    let qi = 0;
    const ranges: Range[] = [];
    let lastEnd = start;
    for (let i = start; i < t.length && qi < needle.length; i++) {
      if (t[i] !== needle[qi]) continue;
      const last = ranges[ranges.length - 1];
      if (last && last[1] === i) last[1] = i + 1;
      else ranges.push([i, i + 1]);
      lastEnd = i + 1;
      qi++;
    }
    if (qi !== needle.length) continue;
    const span = lastEnd - start;
    if (!best || span < best.span || (span === best.span && start < best.start)) {
      best = { ranges, span, start };
      if (span === needle.length) return ranges;
    }
  }
  return best ? best.ranges : null;
}

export function fuzzyRanges(text: string | undefined, query: string | undefined, caseSensitive: boolean) {
  const t = text || "";
  const needle = Array.from(query || "")
    .map((ch) => normChar(ch, caseSensitive))
    .join("");
  if (!needle) return null;
  const ranges: Range[] = [];
  let qi = 0;
  for (let i = 0; i < t.length && qi < needle.length; i++) {
    if (normChar(t[i]!, caseSensitive) !== needle[qi]) continue;
    const last = ranges[ranges.length - 1];
    if (last && last[1] === i) last[1] = i + 1;
    else ranges.push([i, i + 1]);
    qi++;
  }
  return qi === needle.length ? ranges : null;
}
