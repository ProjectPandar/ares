declare function test(name: string, run: () => void): void;
declare function describe(name: string, run: () => void): void;
declare function expect<T>(value: T): {
  toBe(value: unknown): void;
  toHaveLength(value: number): void;
  toBeGreaterThan(value: number): void;
  toContain(value: unknown): void;
};

import { DAILY_TIPS, nextTip, previousTip, randomTip } from "./dailyTips";

describe("daily tips", () => {
  test("loads the 37 hints and the five documentation links", () => {
    expect(DAILY_TIPS).toHaveLength(37);
    expect(DAILY_TIPS[0].title).toBe("Precise wall");
    expect(DAILY_TIPS[0].documentation).toContain("precise-wall");
    expect(DAILY_TIPS.filter((tip) => tip.documentation)).toHaveLength(5);
    for (const tip of DAILY_TIPS) {
      expect(tip.title.length).toBeGreaterThan(0);
      expect(tip.body.length).toBeGreaterThan(0);
    }
  });
  test("chooses a missing tip and wraps previous and next", () => {
    const shown = DAILY_TIPS.map((_, index) => index).filter((index) => index !== 12);
    expect(randomTip(shown, () => 0)).toBe(12);
    expect(
      randomTip(
        DAILY_TIPS.map((_, index) => index),
        () => 0.5,
      ),
    ).toBe(18);
    expect(nextTip(36)).toBe(0);
    expect(previousTip(0)).toBe(36);
  });
});
