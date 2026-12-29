import { describe, expect, test } from "bun:test";
import { featureOptionCells, formatDistance, formatPercent, roleUsageCells } from "../app/src/preview/legendRows.ts";

const stats = {
  roleUsages: [{ roleId: 2, meters: 1.234, grams: 3.2 }],
  moveTypeTimes: [0, 1, 2, 65, 0, 0, 0, 0, 0, 65, 0],
  moveTypeDistances: [0, 12.4, 2.5, 5, 0, 0, 0, 0, 0, 1234.5, 0],
  totalTravelDistance: 1500,
  totalTravelMoves: 12000,
  totalFilamentChanges: 3,
  totalExtruderChanges: 2,
  totalFilamentLoadTime: 1.2,
  totalFilamentUnloadTime: 0.8,
  totalToolChangeTime: 2.0,
  totalSeamGapDistance: 1000,
  totalSeamScarfDistance: 200,
};

describe("preview legend rows", () => {
  test("format_distance and format_percent follow GCodeViewer", () => {
    expect(formatDistance(0)).toBe("0mm");
    expect(formatDistance(123.4)).toBe("123mm");
    expect(formatDistance(1234.5)).toBe("1.23m");
    expect(formatPercent(0)).toBe("0");
    expect(formatPercent(0.0005)).toBe("<0.1");
    expect(formatPercent(0.1234)).toBe("12.3");
  });

  test("line type option cells use source usage columns", () => {
    const wipe = featureOptionCells("Wipes", stats, 100, 1234);
    expect(wipe).toEqual({
      time: "1m5s",
      percent: "65.0",
      distance: "1.23m",
      count: "1.2K",
      usage: ["1.23m", "1.2K"],
    });
    const travel = featureOptionCells(
      "Travels",
      { ...stats, moveTypeTimes: [0, 0, 0, 0, 0, 0, 0, 0, 1500, 0, 0] },
      100,
      4,
    );
    expect(travel.usage).toEqual(["1.50m", "12K"]);
    expect(travel.distance).toBe("1.50m");
    expect(travel.count).toBe("12K");
    const tool = featureOptionCells("ToolChanges", stats, 100, 2);
    expect(tool.distance).toBe("");
    expect(tool.count).toBe("2");
    expect(tool.usage).toEqual(["2", ""]);
    expect(tool.time).toBe("4s");
    const seams = featureOptionCells("Seams", stats, 100, 5);
    expect(seams.distance).toBe("1.20m");
    expect(seams.usage).toEqual(["1.20m", "5"]);
  });

  test("role usage cells format meters and grams", () => {
    expect(roleUsageCells(2, stats)).toEqual(["1.23m", "3.20g"]);
    expect(roleUsageCells(7, stats)).toEqual(["0.00m", "0.00g"]);
  });
});
