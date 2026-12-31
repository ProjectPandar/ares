import { describe, expect, test } from "bun:test";
import {
  layerTimeLabel,
  layerTimeTable,
  shortAndSplittedTime,
  tickTooltip,
} from "../app/src/preview/layerTicks.ts";

describe("layer slider estimated times", () => {
  test("short_and_splitted_time keeps the get_time_dhms fields without spaces", () => {
    expect(shortAndSplittedTime(0.5)).toBe("0s");
    expect(shortAndSplittedTime(2.5)).toBe("2s");
    expect(shortAndSplittedTime(61.2)).toBe("1m1s");
    expect(shortAndSplittedTime(3600)).toBe("1h0m0s");
    expect(shortAndSplittedTime(3661.5)).toBe("1h1m1s");
    expect(shortAndSplittedTime(90061)).toBe("1d1h1m");
  });

  test("SetLayersTimes sums layer times and pads multi-extruder duplicate layers with the total time", () => {
    const zs = new Float32Array([0.2, 0.4, 0.6]);
    const single = layerTimeTable(new Float32Array([10, 20]), zs, 30, false);
    expect(single.times).toEqual([10, 30]);
    expect(layerTimeLabel(0, single, zs)).toBe("10s");
    expect(layerTimeLabel(1, single, zs)).toBe("30s");
    expect(layerTimeLabel(2, single, zs)).toBe("");
    expect(layerTimeLabel(3, single, zs)).toBe("error");

    const multi = layerTimeTable(new Float32Array([10, 20]), zs, 99, true);
    expect(multi.times).toEqual([10, 30, 99]);
    expect(layerTimeLabel(0, multi, zs)).toBe("10s");
    expect(layerTimeLabel(1, multi, zs)).toBe("30s");
    expect(layerTimeLabel(2, multi, zs)).toBe("1m39s");

    const equal = layerTimeTable(new Float32Array([10, 20]), new Float32Array([0.2, 0.4]), 30, true);
    expect(layerTimeLabel(1, equal, new Float32Array([0.2, 0.4]))).toBe("30s");
    expect(layerTimeLabel(0, layerTimeTable(new Float32Array(), zs, 0, false), zs)).toBe("");
  });

  test("a tick tooltip starts with the previous layer's time", () => {
    const tick = { printZ: 0.4, type: "PausePrint", extruder: 1, color: "#FFFFFF", extra: "" };
    expect(tickTooltip({ layer: 2, label: "Pause", tick }, "M400", "", "1m1s")).toBe(
      '1m1s\nPause: "M400"',
    );
    expect(tickTooltip({ layer: 0, label: "Pause", tick }, "M400", "", "")).toBe('Pause: "M400"');
    expect(tickTooltip({ layer: 2, label: "Color", tick: { ...tick, type: "ColorChange" } }, "", "", "1m1s")).toBe("");
  });
});
