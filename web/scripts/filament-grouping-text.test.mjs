import { describe, expect, test } from "bun:test";
import { groupingComparison, numberFormat } from "../app/src/preview/filamentGroupingText.ts";

const stats = (single, best, curr) => ({
  single: { filament_flush_weight: single[0], flush_filament_change_count: single[1], filament_change_count: single[2] },
  best: { filament_flush_weight: best[0], flush_filament_change_count: best[1], filament_change_count: best[2] },
  curr: { filament_flush_weight: curr[0], flush_filament_change_count: curr[1], filament_change_count: curr[2] },
});

describe("filament grouping tips", () => {
  test("number_format keeps the first three digits above 1000", () => {
    expect(numberFormat(999.9)).toBe(999);
    expect(numberFormat(1000)).toBe(1000);
    expect(numberFormat(1234.5)).toBe(123);
    expect(numberFormat(12345)).toBe(123);
  });

  test("optimal current shows the one-nozzle saving", () => {
    expect(groupingComparison(stats([6, 12, 12], [7, 6, 12], [7, 6, 12]))).toEqual({
      anyMoreToBest: false,
      anyLessToSingle: true,
      tip: "Increase 1g filament and save 6 changes compared to a printer with one nozzle.",
    });
  });

  test("bad manual shows both optimal sentences and singular change", () => {
    expect(groupingComparison(stats([6, 12, 12], [7, 6, 12], [6, 12, 12]))).toEqual({
      anyMoreToBest: true,
      anyLessToSingle: false,
      tip: "Save 1g filament and increase 6 changes compared to optimal grouping.",
    });
    expect(groupingComparison(stats([0, 2, 2], [0, 1, 1], [0, 2, 2])).tip).toBe(
      "Increase 0g filament and 1 change compared to optimal grouping.",
    );
  });
});
