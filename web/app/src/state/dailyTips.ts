import hints from "../../../../OrcaSlicer/resources/data/hints.ini?raw";

export interface DailyTip {
  title: string;
  body: string;
  documentation?: string;
}

/** `HintDatabase::load_hints_from_file` (HintNotification.cpp): the text is a headline, `\n` and the body. */
export const DAILY_TIPS: DailyTip[] = hints
  .split(/^\[hint:[^\]]*\]$/m)
  .slice(1)
  .map((section) => {
    const value = (key: string) => section.match(new RegExp(`^${key} = (.*)$`, "m"))?.[1];
    const [title = "", ...body] = (value("text") ?? "").split("\\n");
    return { title, body: body.join("\n"), documentation: value("documentation_link") };
  });

/** A random tip not in `shown`; after every tip was shown the list starts again (`clear_used`). */
export function randomTip(shown: readonly number[], random = Math.random): number {
  const candidates = DAILY_TIPS.map((_, index) => index).filter((index) => !shown.includes(index));
  const pool = candidates.length > 0 ? candidates : DAILY_TIPS.map((_, index) => index);
  return pool[Math.min(pool.length - 1, Math.floor(random() * pool.length))];
}

export const nextTip = (index: number) => (index + 1) % DAILY_TIPS.length;
export const previousTip = (index: number) => (index - 1 + DAILY_TIPS.length) % DAILY_TIPS.length;
